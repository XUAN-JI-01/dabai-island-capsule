; Build with the Unicode NSIS 3 compiler. PAYLOAD_DIR is the built portable folder.
Unicode true
RequestExecutionLevel user
ManifestSupportedOS all
SetCompressor /SOLID lzma
CRCCheck force
AllowSkipFiles off

!include "MUI2.nsh"
!define PRODUCT "大白的岛-灵动胶囊"
!ifndef PAYLOAD_DIR
  !error "Specify /DPAYLOAD_DIR=<absolute portable directory>"
!endif
!ifndef OUTPUT_EXE
  !error "Specify /DOUTPUT_EXE=<absolute output exe>"
!endif

Name "${PRODUCT}"
Caption "${PRODUCT} V1.0（尝鲜版）"
OutFile "${OUTPUT_EXE}"
InstallDir "$EXEDIR\${PRODUCT}"
VIProductVersion "1.0.0.0"
VIAddVersionKey /LANG=2052 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=2052 "ProductVersion" "V1.0（尝鲜版）"
VIAddVersionKey /LANG=2052 "FileVersion" "1.0.0.0"
VIAddVersionKey /LANG=2052 "FileDescription" "${PRODUCT} · Windows x64 便携自解压包"
VIAddVersionKey /LANG=2052 "CompanyName" "XUAN-JI"
VIAddVersionKey /LANG=2052 "LegalCopyright" "XUAN-JI 及上游贡献者，详见随附许可"
!define MUI_ICON "${PAYLOAD_DIR}\assets\dabai.ico"

!define MUI_PAGE_HEADER_TEXT "选择胶囊存放位置"
!define MUI_DIRECTORYPAGE_TEXT_TOP "主程序、Codex 适配器和使用说明会一起解压到这个文件夹。建议选择以后会保留的位置。"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "胶囊已就绪"
!define MUI_FINISHPAGE_TEXT "下次可从所选文件夹直接打开「${PRODUCT}.exe」。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PRODUCT}.exe"
!define MUI_FINISHPAGE_RUN_TEXT "立即打开${PRODUCT}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "SimpChinese"

Section
  SetOutPath "$INSTDIR"
  File "${PAYLOAD_DIR}\${PRODUCT}.exe"
  File "${PAYLOAD_DIR}\daozai-codex-adapter.exe"
  File "${PAYLOAD_DIR}\使用说明.md"
  File "${PAYLOAD_DIR}\会话与消息.md"
  File "${PAYLOAD_DIR}\CHANGELOG.md"
  File "${PAYLOAD_DIR}\LICENSE"
  File "${PAYLOAD_DIR}\PRIVACY.md"
  File "${PAYLOAD_DIR}\THIRD_PARTY_NOTICES.txt"
  SetOutPath "$INSTDIR\assets"
  File "${PAYLOAD_DIR}\assets\dabai.ico"
  File "${PAYLOAD_DIR}\assets\dabai-mark.png"
  SetOutPath "$INSTDIR\assets\desk-lucide"
  File "${PAYLOAD_DIR}\assets\desk-lucide\LICENSE"
  SetOutPath "$INSTDIR\integrations\doubao"
  File "${PAYLOAD_DIR}\integrations\doubao\README.md"
  File "${PAYLOAD_DIR}\integrations\doubao\island_events.py"
  SetOutPath "$INSTDIR"
SectionEnd
