# Builds unoKernel and boots it in QEMU.
#
#   tools\run.ps1            boot in a window, with the serial output here
#   tools\run.ps1 -Release   the same, with an optimized build
#   tools\run.ps1 -Test      run the self tests without a window
#
# These also add programs of your own, and run commands when the kernel starts:
#
#   tools\run.ps1 -Program C:\path\to\miloOS -Autostart 'run miloOS'
#
# Add -Logo C:\path\to\picture.png to replace the logo at the start.
#
# With a window, the virtual machine keeps its files in target/boot/<profile>/run.
# Put programs into the folder esp/programs there. disk.img has its files, and
# usb.img is a USB drive. Commands in esp/autostart.txt run at the start, and
# esp/logo.png is the logo if it exists.
#
# It also works on Linux with PowerShell 7, QEMU and OVMF installed.

[CmdletBinding()] # refuses mistyped options
param([switch]$Test, [switch]$Release, [string[]]$Program = @(), [string[]]$Autostart, [string]$Logo)

$ErrorActionPreference = 'Stop'
if ($Test -and ($Program -or $Autostart -or $Logo)) { throw 'The self tests have their own files.' }
$root = Split-Path -Parent $PSScriptRoot
$profileName = if ($Release) { 'release' } else { 'debug' }
$timeoutSeconds = 240
. (Join-Path $PSScriptRoot 'disk.ps1')

function Find-Tool($name, $folder) {
    $found = Get-Command $name -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.Source }
    $path = Join-Path $folder "$name.exe"
    if (Test-Path -LiteralPath $path) { return $path }
    throw "$name was not found. Install it, or add it to PATH."
}

$cargo = Find-Tool 'cargo' "$HOME/.cargo/bin"
$qemu = Find-Tool 'qemu-system-x86_64' "$env:ProgramFiles/qemu"
$firmware = @(
    (Join-Path (Split-Path -Parent $qemu) 'share/edk2-x86_64-code.fd'), # QEMU for Windows
    '/usr/share/OVMF/OVMF_CODE_4M.fd' # Debian and Ubuntu
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $firmware) { throw 'UEFI firmware for QEMU was not found.' }

function Invoke-Build($project, $extra) {
    # Cargo reports progress as errors, which must not stop the script.
    $ErrorActionPreference = 'Continue'
    $options = @('build', '--manifest-path', (Join-Path $project 'Cargo.toml'),
        '--target-dir', (Join-Path $root 'target')) + $extra
    if ($Release) { $options += '--release' }
    Push-Location -LiteralPath $project
    try { & $cargo @options | Out-Host } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
}

# Builds the kernel and lays it out the way the firmware expects to find it, with
# the programs next to it. Returns the folder that QEMU runs in.
function Build-Kernel($name, $features) {
    Invoke-Build $root $(if ($features) { @('--features', $features) } else { @() })
    $folder = Join-Path $root "target/boot/$profileName/$name"
    $boot = Join-Path $folder 'esp/EFI/BOOT'
    New-Item -ItemType Directory -Force $boot | Out-Null
    Copy-Item -LiteralPath (Join-Path $root "target/x86_64-unknown-uefi/$profileName/unokernel.efi") `
        (Join-Path $boot 'BOOTX64.EFI')
    $fonts = Join-Path $folder 'esp/fonts'
    New-Item -ItemType Directory -Force $fonts | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'assets/fonts/letters.bin') $fonts
    # Programs that someone else put there stay.
    $programs = Join-Path $folder 'esp/programs'
    New-Item -ItemType Directory -Force $programs | Out-Null
    # Programs are single files, or folders with a main.rs.
    $sources = Get-ChildItem -LiteralPath (Join-Path $root 'programs/src/bin') |
        Where-Object { $_.Extension -eq '.rs' -or (Test-Path -LiteralPath (Join-Path $_.FullName 'main.rs')) }
    foreach ($source in $sources) {
        # This one is only for the self tests.
        if ($source.BaseName -eq 'test' -and -not $Test) { continue }
        Copy-Item -LiteralPath (Join-Path $root "target/x86_64-unknown-none/$profileName/$($source.BaseName)") $programs
    }
    return $folder
}

function Start-Qemu($folder, $memory, $extra) {
    $options = @(
        '-machine', 'q35', '-smp', '4', '-m', $memory,
        '-drive', "`"if=pflash,format=raw,unit=0,readonly=on,file=$firmware`"",
        '-drive', 'format=raw,file=fat:rw:esp'
    ) + $extra
    # This parameter treats [ and ] as wildcards, so escape them.
    $literal = [WildcardPattern]::Escape($folder)
    $process = Start-Process $qemu $options -WorkingDirectory $literal -NoNewWindow -PassThru
    $null = $process.Handle # without this, PowerShell loses the exit code
    return $process
}

if (-not $Test) {
    Invoke-Build (Join-Path $root 'programs') @()
    $folder = Build-Kernel 'run' ''
    foreach ($path in $Program) { Copy-Item -LiteralPath $path (Join-Path $folder 'esp/programs') }
    if ($Logo) { Copy-Item -LiteralPath $Logo (Join-Path $folder 'esp/logo.png') }
    # Without this option, the commands from the last time stay.
    if ($PSBoundParameters.ContainsKey('Autostart')) {
        [IO.File]::WriteAllLines((Join-Path $folder 'esp/autostart.txt'), $Autostart)
    }
    # This disk stays, so that programs find what they stored.
    $disk = Join-Path $folder 'disk.img'
    if (-not (Test-Path -LiteralPath $disk)) { New-Disk $disk 64 }
    # Only used if there is no other disk with a partition for the kernel.
    $stick = Join-Path $folder 'usb.img'
    if (-not (Test-Path -LiteralPath $stick)) { New-Disk $stick 16 }
    $sound = if ($env:OS -eq 'Windows_NT') { 'dsound' } else { 'none' }
    $process = Start-Qemu $folder '1G' @('-serial', 'stdio', '-device', 'qemu-xhci', '-device', 'usb-kbd',
        '-device', 'usb-tablet', '-audiodev', "$sound,id=sound", '-device', 'intel-hda',
        '-device', 'hda-output,audiodev=sound', '-nic', 'user,model=e1000e',
        '-drive', 'if=none,id=storage,format=raw,file=disk.img', '-device', 'nvme,serial=uno,drive=storage',
        '-drive', 'if=none,id=stick,format=raw,file=usb.img', '-device', 'usb-storage,drive=stick')
    try { $process.WaitForExit() } finally { if (-not $process.HasExited) { $process.Kill() } }
    exit $process.ExitCode
}

# Finds out how high the first tone in a recording is, in hertz.
function Get-Tone($path) {
    if (-not (Test-Path -LiteralPath $path)) { return 0 }
    $bytes = [IO.File]::ReadAllBytes($path)
    # After the header, there are 16 bits for each of two speakers.
    $rate = [BitConverter]::ToInt32($bytes, 24)
    $read = { param($i) [BitConverter]::ToInt16($bytes, 44 + $i * 4) }
    $count = [Math]::Floor(($bytes.Length - 44) / 4)
    $start = 0
    while ($start -lt $count -and [Math]::Abs((& $read $start)) -lt 1000) { $start += 37 }
    $length = [int]($rate / 2)
    if ($start + $length -gt $count) { return 0 }
    $waves = 0
    $wasPositive = $true
    for ($i = $start; $i -lt $start + $length; $i++) {
        $isPositive = (& $read $i) -gt 0
        if ($isPositive -and -not $wasPositive) { $waves++ }
        $wasPositive = $isPositive
    }
    return $waves * 2
}

# QEMU's exit code comes from `cpu::exit_vm`: 33 for success, 35 for a panic. It
# is 0 if the virtual machine turned off by itself.
$tests = @(
    @{ Name = 'self-test'; Exit = 33; Text = 'test: all passed' },
    @{ Name = 'fault-test'; Exit = 35; Text = 'CPU exception 13: general protection fault' },
    @{ Name = 'stack-test'; Exit = 35; Text = 'the kernel stack is full' },
    @{ Name = 'poweroff-test'; Exit = 0; Text = 'turning off' }
)
$failed = 0
try {
    Invoke-Build (Join-Path $root 'programs') @()
    # A folder per run, so that runs cannot disturb each other.
    $emptyDisk = Join-Path $root "target/boot/$profileName/empty-$PID.img"
    New-Item -ItemType Directory -Force (Split-Path -Parent $emptyDisk) | Out-Null
    New-Disk $emptyDisk 4
    foreach ($t in $tests) {
        $t.Folder = Build-Kernel "$($t.Name)-$PID" $t.Name
        Copy-Item -LiteralPath $emptyDisk (Join-Path $t.Folder 'nvme.img')
        Copy-Item -LiteralPath $emptyDisk (Join-Path $t.Folder 'sata.img')
        Copy-Item -LiteralPath $emptyDisk (Join-Path $t.Folder 'sd.img')
        Copy-Item -LiteralPath $emptyDisk (Join-Path $t.Folder 'usb.img')
        [IO.File]::WriteAllText((Join-Path $t.Folder 'esp/autostart.txt'), "# For the tests`r`nrun hello autostart`r`n")
    }
    foreach ($t in $tests) {
        # With icount, time in the virtual machine depends on the instructions it
        # runs. Otherwise it would lose timer ticks when the computer is busy.
        $t.Process = Start-Qemu $t.Folder '256M' @('-display', 'none', '-no-reboot', '-serial', 'file:serial.txt',
            '-icount', 'shift=2,sleep=off',
            '-device', 'qemu-xhci,id=usb,p2=8,p3=8', '-device', 'usb-kbd,bus=usb.0,port=1',
            '-device', 'usb-hub,bus=usb.0,port=2', '-device', 'usb-kbd,bus=usb.0,port=2.3',
            '-device', 'usb-mouse,bus=usb.0,port=2.1', '-device', 'usb-tablet,bus=usb.0,port=3',
            '-drive', 'if=none,id=stick,format=raw,cache=unsafe,file=usb.img',
            '-device', 'usb-storage,bus=usb.0,port=5,drive=stick',
            # Each card has a network of its own, which leads nowhere else.
            '-netdev', 'user,id=one,restrict=on', '-device', 'e1000,netdev=one,romfile=',
            '-netdev', 'user,id=two,restrict=on', '-device', 'e1000e,netdev=two,romfile=',
            '-netdev', 'user,id=three,restrict=on', '-device', 'usb-net,bus=usb.0,port=4,netdev=three',
            '-audiodev', 'wav,id=sound,path=sound.wav', '-device', 'intel-hda',
            '-device', 'hda-output,audiodev=sound',
            '-drive', 'if=none,id=nvme,format=raw,cache=unsafe,file=nvme.img', '-device', 'nvme,serial=uno,drive=nvme',
            '-drive', 'if=none,id=sd,format=raw,cache=unsafe,file=sd.img', '-device', 'sdhci-pci', '-device', 'sd-card,drive=sd',
            '-drive', 'format=raw,cache=unsafe,file=sata.img',
            '-device', 'isa-debug-exit,iobase=0xf4,iosize=0x04')
    }

    $deadline = (Get-Date).AddSeconds($timeoutSeconds)
    foreach ($t in $tests) {
        $left = [Math]::Max(0, [int]($deadline - (Get-Date)).TotalMilliseconds)
        if ($t.Process.WaitForExit($left)) {
            $result = "exit code $($t.Process.ExitCode)"
            $passed = $t.Process.ExitCode -eq $t.Exit
        } else {
            $t.Process.Kill()
            $t.Process.WaitForExit()
            $result = "timed out after $timeoutSeconds seconds"
            $passed = $false
        }
        $log = Join-Path $t.Folder 'serial.txt'
        $output = if (Test-Path -LiteralPath $log) { [IO.File]::ReadAllText($log) } else { '' }
        if (-not $output.Contains($t.Text)) { $passed = $false }
        if ($passed -and $t.Name -eq 'self-test') {
            $tone = Get-Tone (Join-Path $t.Folder 'sound.wav')
            if ([Math]::Abs($tone - 1000) -gt 10) {
                $result = "played a tone of $tone hertz instead of 1000"
                $passed = $false
            }
        }
        if ($passed) {
            Write-Host "PASS  $($t.Name)"
        } else {
            $failed++
            Write-Host "FAIL  $($t.Name): $result, expected exit code $($t.Exit) and '$($t.Text)'"
            Write-Host $output
        }
    }
} finally {
    if ($emptyDisk) { Remove-Item -LiteralPath $emptyDisk -ErrorAction SilentlyContinue }
    foreach ($t in $tests) {
        if ($t.Process -and -not $t.Process.HasExited) {
            $t.Process.Kill()
            $t.Process.WaitForExit()
        }
        if ($t.Folder) {
            Remove-Item -LiteralPath $t.Folder -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
exit $failed
