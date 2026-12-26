; Overlay installs leave obsolete versioned files outside the new inventory.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\engine\resources.json" 0 ossia_engine_done
  IfFileExists "$INSTDIR\engine\bin\lilypond.exe" 0 ossia_engine_done
  ClearErrors
  RMDir /r "$INSTDIR\engine"
  IfErrors 0 ossia_engine_done
  Abort "Cannot replace the Ossia engine. Close Ossia and retry the installation."
  ossia_engine_done:
!macroend
