; Findex's additions to Tauri's NSIS installer (bundle.windows.nsis.installerHooks).

; Stop detached helper processes (findex-index.exe / findex-engine.exe) before replacing or removing helper\
; so upgrades and uninstalls never fail with "Error opening file for writing".
!macro FINDEX_STOP_HELPERS
  nsExec::ExecToStack 'taskkill /F /IM findex-index.exe'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM findex-engine.exe'
  Pop $0
  Pop $1
  Sleep 300
!macroend

; The helper folder is replaced whole: an update would otherwise leave behind what an older version had there and
; this one doesn't (another ffmpeg's DLLs).
!macro NSIS_HOOK_PREINSTALL
  !insertmacro FINDEX_STOP_HELPERS
  ${If} $INSTDIR != ""
    RMDir /r "$INSTDIR\helper"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro FINDEX_STOP_HELPERS
!macroend

; "Delete the application data" also removes Findex's model (865 MB), semantic index, and disk index.
; Never runs during an in-place upgrade.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\Findex\Models"
    RMDir /r "$LOCALAPPDATA\Findex\index"
    RMDir /r "$LOCALAPPDATA\Findex\DiskIndex"
    RMDir "$LOCALAPPDATA\Findex"
  ${EndIf}
!macroend
