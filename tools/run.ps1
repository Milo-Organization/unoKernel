# Builds unoKernel and boots it in QEMU.
#
#   tools\run.ps1            boot in a window, with the serial output here
#   tools\run.ps1 -Release   the same, with an optimized build
#   tools\run.ps1 -Test      run the self tests without a window
#
# With a window, the virtual machine keeps its files in target/boot/<profile>/run.
# Put programs into the folder esp/programs there. disk.img is its storage.
#
# It also works on Linux with PowerShell 7, QEMU and OVMF installed.

[CmdletBinding()] # refuses mistyped options
param([switch]$Test, [switch]$Release)

$ErrorActionPreference = 'Stop'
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
    # Programs that someone else put there stay.
    $programs = Join-Path $folder 'esp/programs'
    New-Item -ItemType Directory -Force $programs | Out-Null
    foreach ($source in Get-ChildItem -LiteralPath (Join-Path $root 'programs/src/bin') -Filter '*.rs') {
        # This one is only for the self tests.
        if ($source.BaseName -eq 'test' -and -not $Test) { continue }
        Copy-Item -LiteralPath (Join-Path $root "target/x86_64-unknown-none/$profileName/$($source.BaseName)") $programs
    }
    return $folder
}

function Start-Qemu($folder, $extra) {
    $options = @(
        '-machine', 'q35', '-m', '256M', '-net', 'none',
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
    # This disk stays, so that programs find what they stored.
    $disk = Join-Path $folder 'disk.img'
    if (-not (Test-Path -LiteralPath $disk)) { New-Disk $disk 64 }
    $process = Start-Qemu $folder @('-serial', 'stdio', '-device', 'qemu-xhci', '-device', 'usb-kbd',
        '-drive', 'if=none,id=storage,format=raw,file=disk.img', '-device', 'nvme,serial=uno,drive=storage')
    try { $process.WaitForExit() } finally { if (-not $process.HasExited) { $process.Kill() } }
    exit $process.ExitCode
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
    }
    foreach ($t in $tests) {
        # With icount, time in the virtual machine depends on the instructions it
        # runs. Otherwise it would lose timer ticks when the computer is busy.
        $t.Process = Start-Qemu $t.Folder @('-display', 'none', '-no-reboot', '-serial', 'file:serial.txt',
            '-icount', 'shift=2,sleep=off',
            '-device', 'qemu-xhci,id=usb', '-device', 'usb-kbd,bus=usb.0,port=1',
            '-device', 'usb-hub,bus=usb.0,port=2', '-device', 'usb-kbd,bus=usb.0,port=2.3',
            '-drive', 'if=none,id=nvme,format=raw,cache=unsafe,file=nvme.img', '-device', 'nvme,serial=uno,drive=nvme',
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
