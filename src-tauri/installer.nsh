; The game was installed by the launcher, so uninstalling the launcher takes it along. An update
; also runs the uninstaller, and must leave it alone. Logins and settings are the game's own and
; stay, in %APPDATA%\Godot.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}\game"
  ${EndIf}
!macroend

; Before the game had its name, the launcher was called PixelMMORPG. Installing or updating puts
; Veywind beside that one, so take the old program and its shortcuts away. The game, the login and
; the settings are in folders that kept their names, and aren't touched.
!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $R0 HKCU "${MANUKEY}\PixelMMORPG" ""
  ${If} $R0 != ""
  ${AndIf} $R0 != $INSTDIR
  ${AndIf} ${FileExists} "$R0\pixel-launcher.exe"
    ClearErrors
    Delete "$R0\pixel-launcher.exe"
    ${IfNot} ${Errors}
      Delete "$R0\uninstall.exe"
      RMDir "$R0"
      Delete "$SMPROGRAMS\PixelMMORPG.lnk"
      ${If} ${FileExists} "$DESKTOP\PixelMMORPG.lnk"
        Delete "$DESKTOP\PixelMMORPG.lnk"
        CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      ${EndIf}
      ; An update makes no shortcuts of its own.
      ${IfNot} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
        CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      ${EndIf}
      DeleteRegKey HKCU "${WINDOWSUNINSTKEY}\PixelMMORPG"
      DeleteRegKey HKCU "${MANUKEY}\PixelMMORPG"
    ${EndIf}
  ${EndIf}
!macroend
