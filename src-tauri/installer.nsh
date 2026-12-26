; Offers NexOffice under "Open with" and in the Windows settings for default apps. It never
; changes the program that opens a file type now; only the user can do that, in Windows.

!define NEX_CLASSES "Software\Classes"
!define NEX_CAPABILITIES "Software\NexOffice\Capabilities"

!macro NEX_KIND ID LABEL
  WriteRegStr HKCU "${NEX_CLASSES}\NexOffice.${ID}" "" "${LABEL}"
  WriteRegStr HKCU "${NEX_CLASSES}\NexOffice.${ID}\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "${NEX_CLASSES}\NexOffice.${ID}\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro NEX_TYPE EXTENSION ID
  WriteRegStr HKCU "${NEX_CLASSES}\.${EXTENSION}\OpenWithProgids" "NexOffice.${ID}" ""
  WriteRegStr HKCU "${NEX_CAPABILITIES}\FileAssociations" ".${EXTENSION}" "NexOffice.${ID}"
!macroend

!macro NEX_FORGET EXTENSION ID
  DeleteRegValue HKCU "${NEX_CLASSES}\.${EXTENSION}\OpenWithProgids" "NexOffice.${ID}"
  ; Removed only if nothing else is left in them.
  DeleteRegKey /ifempty HKCU "${NEX_CLASSES}\.${EXTENSION}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "${NEX_CLASSES}\.${EXTENSION}"
!macroend

!macro NEX_REFRESH
  ; SHCNE_ASSOCCHANGED: Explorer reads the file types again.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro NEX_KIND "Document" "NexOffice document"
  !insertmacro NEX_KIND "Workbook" "NexOffice workbook"
  !insertmacro NEX_KIND "Presentation" "NexOffice presentation"
  !insertmacro NEX_KIND "Pdf" "PDF document"
  !insertmacro NEX_TYPE "docx" "Document"
  !insertmacro NEX_TYPE "docm" "Document"
  !insertmacro NEX_TYPE "dotx" "Document"
  !insertmacro NEX_TYPE "txt" "Document"
  !insertmacro NEX_TYPE "xlsx" "Workbook"
  !insertmacro NEX_TYPE "xlsm" "Workbook"
  !insertmacro NEX_TYPE "xltx" "Workbook"
  !insertmacro NEX_TYPE "ods" "Workbook"
  !insertmacro NEX_TYPE "csv" "Workbook"
  !insertmacro NEX_TYPE "pptx" "Presentation"
  !insertmacro NEX_TYPE "pptm" "Presentation"
  !insertmacro NEX_TYPE "potx" "Presentation"
  !insertmacro NEX_TYPE "pdf" "Pdf"
  WriteRegStr HKCU "${NEX_CAPABILITIES}" "ApplicationName" "NexOffice"
  WriteRegStr HKCU "${NEX_CAPABILITIES}" "ApplicationDescription" "Lightweight offline office suite"
  WriteRegStr HKCU "Software\RegisteredApplications" "NexOffice" "${NEX_CAPABILITIES}"
  !insertmacro NEX_REFRESH
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; An update runs the old uninstaller first; the new version writes the entries again.
  !insertmacro NEX_FORGET "docx" "Document"
  !insertmacro NEX_FORGET "docm" "Document"
  !insertmacro NEX_FORGET "dotx" "Document"
  !insertmacro NEX_FORGET "txt" "Document"
  !insertmacro NEX_FORGET "xlsx" "Workbook"
  !insertmacro NEX_FORGET "xlsm" "Workbook"
  !insertmacro NEX_FORGET "xltx" "Workbook"
  !insertmacro NEX_FORGET "ods" "Workbook"
  !insertmacro NEX_FORGET "csv" "Workbook"
  !insertmacro NEX_FORGET "pptx" "Presentation"
  !insertmacro NEX_FORGET "pptm" "Presentation"
  !insertmacro NEX_FORGET "potx" "Presentation"
  !insertmacro NEX_FORGET "pdf" "Pdf"
  DeleteRegKey HKCU "${NEX_CLASSES}\NexOffice.Document"
  DeleteRegKey HKCU "${NEX_CLASSES}\NexOffice.Workbook"
  DeleteRegKey HKCU "${NEX_CLASSES}\NexOffice.Presentation"
  DeleteRegKey HKCU "${NEX_CLASSES}\NexOffice.Pdf"
  DeleteRegValue HKCU "Software\RegisteredApplications" "NexOffice"
  DeleteRegKey HKCU "${NEX_CAPABILITIES}"
  ; The remembered folder is only useful to an update.
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
  ${EndIf}
  DeleteRegKey /ifempty HKCU "Software\NexOffice"
  !insertmacro NEX_REFRESH
!macroend
