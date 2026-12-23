# Builds unoKernel and boots it in QEMU.
#
#   tools\run.ps1            boot in a window, with the serial output here
#   tools\run.ps1 -Release   the same, with an optimized build
#   tools\run.ps1 -Test      run the self tests without a window
#
# It also works on Linux with PowerShell 7, QEMU and OVMF installed.

[CmdletBinding()] # refuses mistyped options
param([switch]$Test, [switch]$Release)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$profileName = if ($Release) { 'release' } else { 'debug' }
$timeoutSeconds = 60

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

# Builds the kernel and lays it out the way the firmware expects to find it.
# Returns the folder that QEMU runs in.
function Build-Kernel($name, $features) {
    # Cargo reports progress as errors, which must not stop the script.
    $ErrorActionPreference = 'Continue'
    $options = @('build', '--manifest-path', (Join-Path $root 'Cargo.toml'),
        '--target-dir', (Join-Path $root 'target'))
    if ($Release) { $options += '--release' }
    if ($features) { $options += @('--features', $features) }
    Push-Location -LiteralPath $root
    try { & $cargo @options | Out-Host } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }

    $ErrorActionPreference = 'Stop'
    $folder = Join-Path $root "target/boot/$profileName/$name"
    $boot = Join-Path $folder 'esp/EFI/BOOT'
    New-Item -ItemType Directory -Force $boot | Out-Null
    Copy-Item -LiteralPath (Join-Path $root "target/x86_64-unknown-uefi/$profileName/unokernel.efi") `
        (Join-Path $boot 'BOOTX64.EFI')
    return $folder
}

function Start-Qemu($folder, $extra) {
    $options = @(
        '-machine', 'q35', '-m', '256M', '-net', 'none', '-no-reboot',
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
    $process = Start-Qemu (Build-Kernel 'run' '') @('-serial', 'stdio')
    try { $process.WaitForExit() } finally { if (-not $process.HasExited) { $process.Kill() } }
    exit $process.ExitCode
}

# QEMU's exit code comes from `cpu::exit_vm`: 33 for success, 35 for a panic.
$tests = @(
    @{ Name = 'self-test'; Exit = 33; Text = 'test: all passed' },
    @{ Name = 'fault-test'; Exit = 35; Text = 'CPU exception 13: general protection fault' },
    @{ Name = 'stack-test'; Exit = 35; Text = 'the kernel stack is full' }
)
$failed = 0
try {
    # A folder per run, so that runs cannot disturb each other.
    foreach ($t in $tests) { $t.Folder = Build-Kernel "$($t.Name)-$PID" $t.Name }
    foreach ($t in $tests) {
        $t.Process = Start-Qemu $t.Folder @('-display', 'none', '-serial', 'file:serial.txt',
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
