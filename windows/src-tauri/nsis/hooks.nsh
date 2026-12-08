; ClaudeUsageBar NSIS hooks (bundle.windows.nsis.installerHooks).
; Uninstall removes the per-user autostart entry written by tauri-plugin-autostart
; (value name = productName), so Windows doesn't try to launch a deleted exe.

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ClaudeUsageBar"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "ClaudeUsageBar"
!macroend
