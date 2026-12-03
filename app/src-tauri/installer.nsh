; Hooks de l'installeur NSIS (bundle.windows.nsis.installerHooks).

; Désinstallation : retire le lancement au démarrage de Windows (voir src/autostart.rs).
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Vocailo"
!macroend
