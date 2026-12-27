; Prizel Windows Explorer context menu hooks (files only; matches extract_file_args).
; Uses SHCTX so per-user installs write to HKCU (no admin required) and
; per-machine installs write to HKLM. On Windows 11, classic shell entries
; appear under "Show more options" (Shift+F10).

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\*\shell\Prizel" "" "Convert with Prizel"
  WriteRegStr SHCTX "Software\Classes\*\shell\Prizel" "Icon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr SHCTX "Software\Classes\*\shell\Prizel\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey SHCTX "Software\Classes\*\shell\Prizel"
  DeleteRegKey HKCU "Software\Classes\*\shell\Prizel"
!macroend
