; The game was installed by the launcher, so uninstalling the launcher takes it along. An update
; also runs the uninstaller, and must leave it alone. Logins and settings are the game's own and
; stay, in %APPDATA%\Godot.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}\game"
  ${EndIf}
!macroend
