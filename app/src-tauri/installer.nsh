; Removes the MCP server from Claude Desktop's config, except during an update (old version uninstalled with /UPDATE).
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --mcp-unregister'
  ${EndIf}
!macroend

; Removes launch at startup (see src/autostart.rs).
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Vocailo"
!macroend
