# Makes a file that a virtual machine can use as a disk, with one partition for
# unoKernel on it. Used by run.ps1.

function Get-Checksum([byte[]]$bytes) {
    [uint32]$sum = [uint32]::MaxValue
    foreach ($byte in $bytes) {
        $sum = $sum -bxor $byte
        for ($bit = 0; $bit -lt 8; $bit++) {
            $isOdd = $sum -band 1
            $sum = $sum -shr 1
            if ($isOdd) { $sum = $sum -bxor [uint32]3988292384 }
        }
    }
    return [uint32]($sum -bxor [uint32]::MaxValue)
}

function New-Disk([string]$path, [int]$mebibytes, [int]$sectorSize = 512) {
    $sectors = $mebibytes * 1MB / $sectorSize
    $tableSectors = 16384 / $sectorSize
    $firstUsable = 2 + $tableSectors
    $lastUsable = $sectors - $tableSectors - 2
    # Partitions usually start at 1 MiB.
    $first = 1MB / $sectorSize

    $entries = New-Object byte[] 16384
    $type = [guid]'756E6F4B-6572-4E65-AC2D-73746F726167'
    $type.ToByteArray().CopyTo($entries, 0)
    [guid]::NewGuid().ToByteArray().CopyTo($entries, 16)
    [BitConverter]::GetBytes([uint64]$first).CopyTo($entries, 32)
    [BitConverter]::GetBytes([uint64]$lastUsable).CopyTo($entries, 40)
    [Text.Encoding]::Unicode.GetBytes('unoKernel').CopyTo($entries, 56)
    # Only the first of the 128 entries is used, so most of this is zeros.
    $entriesSum = Get-Checksum $entries

    $diskId = [guid]::NewGuid().ToByteArray()
    function New-Header($own, $other, $table) {
        $header = New-Object byte[] $sectorSize
        [Text.Encoding]::ASCII.GetBytes('EFI PART').CopyTo($header, 0)
        [BitConverter]::GetBytes([uint32]0x10000).CopyTo($header, 8)
        [BitConverter]::GetBytes([uint32]92).CopyTo($header, 12)
        [BitConverter]::GetBytes([uint64]$own).CopyTo($header, 24)
        [BitConverter]::GetBytes([uint64]$other).CopyTo($header, 32)
        [BitConverter]::GetBytes([uint64]$firstUsable).CopyTo($header, 40)
        [BitConverter]::GetBytes([uint64]$lastUsable).CopyTo($header, 48)
        $diskId.CopyTo($header, 56)
        [BitConverter]::GetBytes([uint64]$table).CopyTo($header, 72)
        [BitConverter]::GetBytes([uint32]128).CopyTo($header, 80)
        [BitConverter]::GetBytes([uint32]128).CopyTo($header, 84)
        [BitConverter]::GetBytes($entriesSum).CopyTo($header, 88)
        $sum = Get-Checksum $header[0..91]
        [BitConverter]::GetBytes($sum).CopyTo($header, 16)
        return , $header
    }

    # Tells old tools that the whole disk is in use.
    $protection = New-Object byte[] $sectorSize
    $protection[450] = 0xEE
    [BitConverter]::GetBytes([uint32]1).CopyTo($protection, 454)
    [BitConverter]::GetBytes([uint32]($sectors - 1)).CopyTo($protection, 458)
    $protection[510] = 0x55
    $protection[511] = 0xAA

    $file = [IO.File]::Open($path, 'CreateNew')
    try {
        $file.SetLength($mebibytes * 1MB)
        $write = {
            param($sector, $bytes)
            $file.Position = $sector * $sectorSize
            $file.Write($bytes, 0, $bytes.Length)
        }
        & $write 0 $protection
        & $write 1 (New-Header 1 ($sectors - 1) 2)
        & $write 2 $entries
        & $write ($sectors - $tableSectors - 1) $entries
        & $write ($sectors - 1) (New-Header ($sectors - 1) 1 ($sectors - $tableSectors - 1))
    } finally {
        $file.Close()
    }
}
