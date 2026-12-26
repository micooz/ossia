; Overlay installs leave obsolete versioned files outside the new inventory.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\engine\resources.json" 0 ossia_engine_done
  IfFileExists "$INSTDIR\engine\bin\lilypond.exe" 0 ossia_engine_done
  ; Move the entire tree first so a locked file cannot leave a partial inventory.
  Push $R0
  ClearErrors
  GetTempFileName $R0 "$INSTDIR"
  IfErrors ossia_engine_failed
  Delete "$R0"
  IfErrors ossia_engine_failed
  Rename "$INSTDIR\engine" "$R0"
  IfErrors ossia_engine_failed
  RMDir /r "$R0"
  ClearErrors
  Pop $R0
  Goto ossia_engine_done
  ossia_engine_failed:
  Pop $R0
  Abort "Cannot replace the Ossia engine. Close Ossia and retry the installation."
  ossia_engine_done:
!macroend
