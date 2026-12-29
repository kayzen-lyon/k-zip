; Menu du clic droit : tout est écrit pour l'utilisateur courant, et retiré à la désinstallation.
!macro KZIP_VERB CLE NOM TITRE OPTION
  WriteRegStr HKCU "Software\Classes\${CLE}\shell\${NOM}" "" "${TITRE}"
  WriteRegStr HKCU "Software\Classes\${CLE}\shell\${NOM}" "Icon" "$INSTDIR\kzip-app.exe"
  WriteRegStr HKCU "Software\Classes\${CLE}\shell\${NOM}\command" "" '"$INSTDIR\kzip-app.exe" ${OPTION} "%1"'
!macroend

!macro KZIP_ARCHIVE EXT
  !insertmacro KZIP_VERB "SystemFileAssociations\${EXT}" "KZip.Extraire" "Extraire avec K. Zip" "--extraire"
  !insertmacro KZIP_VERB "SystemFileAssociations\${EXT}" "KZip.Analyser" "Analyser avec K. Zip" "--analyser"
!macroend

!macro KZIP_OUBLIER EXT
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\${EXT}\shell\KZip.Extraire"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\${EXT}\shell\KZip.Analyser"
!macroend

!macro KZIP_CHAQUE MACRO
  !insertmacro ${MACRO} ".zip"
  !insertmacro ${MACRO} ".7z"
  !insertmacro ${MACRO} ".rar"
  !insertmacro ${MACRO} ".tar"
  !insertmacro ${MACRO} ".gz"
  !insertmacro ${MACRO} ".tgz"
  !insertmacro ${MACRO} ".bz2"
  !insertmacro ${MACRO} ".xz"
  !insertmacro ${MACRO} ".zst"
  !insertmacro ${MACRO} ".cab"
  !insertmacro ${MACRO} ".iso"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro KZIP_VERB "*" "KZip.Compresser" "Compresser avec K. Zip" "--compresser"
  !insertmacro KZIP_VERB "Directory" "KZip.Compresser" "Compresser avec K. Zip" "--compresser"
  !insertmacro KZIP_CHAQUE KZIP_ARCHIVE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey HKCU "Software\Classes\*\shell\KZip.Compresser"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\KZip.Compresser"
  !insertmacro KZIP_CHAQUE KZIP_OUBLIER
!macroend
