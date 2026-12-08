; Hooks de l'installeur NSIS (bundle.windows.nsis.installerHooks).

; Before the files go: removes Vocailo's MCP server from Claude Desktop's config (src/claude/desktop.rs).
; Not during an update (the old version is uninstalled with /UPDATE): the entry stays valid.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --mcp-unregister'
  ${EndIf}
!macroend

; Désinstallation : retire le lancement au démarrage de Windows (voir src/autostart.rs).
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Vocailo"
!macroend
