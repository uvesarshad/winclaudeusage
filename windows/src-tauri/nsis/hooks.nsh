; ClaudeUsageBar NSIS hooks (bundle.windows.nsis.installerHooks).
;
; Always: remove the per-user autostart entry written by tauri-plugin-autostart
; (value name = productName), so Windows doesn't try to launch a deleted exe.
;
; When the user ticks "Delete the application data" (never during an update):
; the app keeps its data under "ClaudeUsageBar", not under the bundle identifier
; that Tauri's uninstaller cleans, so remove it here too:
;   %APPDATA%\ClaudeUsageBar        settings.json, state.json
;   %LOCALAPPDATA%\ClaudeUsageBar   history.json, signin-webview\, webfetch\
;                                   (this is also $INSTDIR; it is empty of app files by now)
;   Credential Manager              ClaudeUsageBar/<account>[/partN] (the saved cookies)

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ClaudeUsageBar"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "ClaudeUsageBar"

  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$APPDATA\ClaudeUsageBar"
    RMDir /r "$LOCALAPPDATA\ClaudeUsageBar"
    nsExec::Exec `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "cmdkey /list | Select-String 'target=(ClaudeUsageBar/\S+)' | ForEach-Object { cmdkey /delete:$$($$_.Matches[0].Groups[1].Value) }"`
    Pop $0
  ${EndIf}
!macroend
