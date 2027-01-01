"""Compile a payload-free native finish-page fixture from the real installer template."""
import argparse
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument("--makensis", required=True)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
nsis = Path(__file__).resolve().parents[1]
app = nsis.parent
config = json.loads((app / "tauri.conf.json").read_text(encoding="utf-8"))
setup = config['bundle']['windows']['nsis']
source = (nsis / 'installer.nsi').read_text(encoding='utf-8')
finish = source[source.index('!define MUI_FINISHPAGE_NOAUTOCLOSE'):source.index('Function RunMainBinary')]
args.output = args.output.resolve()
args.output.mkdir(parents=True, exist_ok=True)
script = args.output / 'finish-smoke.nsi'
exe = args.output / 'finish-smoke.exe'
lines = [
    'Unicode true', '!include MUI2.nsh', '!include FileFunc.nsh',
    'Name "BlockEra Launcher"', f'OutFile "{exe}"',
    'InstallDir "$TEMP\\BlockEra-UI-Test"', 'RequestExecutionLevel user',
    '!define PRODUCTNAME "BlockEra Launcher"',
    f'!define BLOCKERA_PORTAL_ASSETS "{nsis / "portal"}"',
    f'!define MUI_ICON "{app / "icons/icon.ico"}"',
    f'!define MUI_WELCOMEFINISHPAGE_BITMAP "{nsis / "sidebar.bmp"}"',
    '!insertmacro MUI_PAGE_INSTFILES', finish,
]
for lang in setup['languages']:
    lines.extend([f'!insertmacro MUI_LANGUAGE "{lang}"', f'LangString createDesktop ${{LANG_{lang.upper()}}} "Desktop shortcut"'])
lines += [
    '!include "${BLOCKERA_PORTAL_ASSETS}\\strings.nsh"',
    'Function .onInit', '  StrCpy $LANGUAGE ${LANG_ENGLISH}',
    '  ${GetOptions} $CMDLINE "/LANG=" $0', '  ${IfNot} ${Errors}',
    '    StrCpy $LANGUAGE $0', '  ${EndIf}', 'FunctionEnd',
    'Section', '  DetailPrint "UI smoke test, no files installed"', 'SectionEnd',
    'Function RunMainBinary', 'FunctionEnd',
    'Function CreateOrUpdateDesktopShortcut', 'FunctionEnd',
    'Function SkipIfPassive', 'FunctionEnd',
]
script.write_text('\n'.join(lines) + '\n', encoding='utf-8-sig')
subprocess.run([args.makensis, str(script)], check=True)
print(exe)
