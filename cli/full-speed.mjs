// Windows runs a program without a window on its slow, saving cores: up to twice the time. This takes that saving off ONE process, the one of the
// program. It changes no setting of the computer and ends with the process. If it cannot be done, the program only goes slower.
import { spawn } from 'node:child_process';

/** The program does the same with its own processes: it is given these lines with PID in the place of the number. */
export const lines = pid => `
Add-Type -Namespace PenpotCli -Name Power -MemberDefinition '
  [StructLayout(LayoutKind.Sequential)] public struct State { public uint Version; public uint ControlMask; public uint StateMask; }
  [DllImport("kernel32.dll", SetLastError = true)] public static extern bool SetProcessInformation(System.IntPtr handle, int kind, ref State state, uint size);'
$state = New-Object PenpotCli.Power+State
$state.Version = 1; $state.ControlMask = 1; $state.StateMask = 0
if (-not [PenpotCli.Power]::SetProcessInformation((Get-Process -Id ${pid}).Handle, 4, [ref]$state, 12)) { exit 1 }`;

/** Not detached: PowerShell without a console ends at once and does nothing. */
export function fullSpeed(pid) {
  if (process.platform !== 'win32' || !Number.isInteger(pid)) return;
  spawn('powershell', ['-NoProfile', '-NonInteractive', '-Command', lines(pid)], { stdio: 'ignore', windowsHide: true }).on('error', () => {}).unref();
}
