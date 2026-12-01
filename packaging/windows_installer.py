"""Generate Windows installers with explicit owned-file uninstall manifests."""
from pathlib import Path
import subprocess
import uuid
import xml.etree.ElementTree as ET

APP_ID = 'io.github.raman118.rlc'
NAMESPACE = uuid.UUID('41d967e7-e678-51c8-9269-382db4561e7e')
EXTENSIONS = ['mp4', 'mkv', 'webm', 'mov', 'avi', 'mpeg', 'ts', 'mp3', 'flac', 'wav', 'ogg', 'aac', 'm4a', 'm3u', 'm3u8']


def nsis_quote(value):
    return str(value).replace('$', '$$').replace('"', '$\\"').replace('\n', '')


def nsis_script(stage, output, version):
    # Each uninstall operation names a file we installed; never recursively remove
    # an arbitrary user-selected directory or delete other applications' values.
    files = sorted(p for p in stage.rglob('*') if p.is_file())
    script = [
        'Unicode true', '!include "MUI2.nsh"', f'Name "RLC {version}"',
        f'!define MUI_ICON "{nsis_quote(stage / "rlc.ico")}"',
        f'!define MUI_UNICON "{nsis_quote(stage / "rlc.ico")}"',
        f'OutFile "{nsis_quote(output)}"', 'RequestExecutionLevel user',
        'InstallDir "$LOCALAPPDATA\\Programs\\RLC"',
        f'InstallDirRegKey HKCU "Software\\{APP_ID}" "InstallDir"',
        '!insertmacro MUI_PAGE_WELCOME', f'!insertmacro MUI_PAGE_LICENSE "{nsis_quote(stage / "licenses/RLC-LICENSE.txt")}"',
        '!insertmacro MUI_PAGE_COMPONENTS', '!insertmacro MUI_PAGE_DIRECTORY', '!insertmacro MUI_PAGE_INSTFILES',
        '!define MUI_FINISHPAGE_RUN "$INSTDIR\\rlc-launcher.exe"', '!insertmacro MUI_PAGE_FINISH',
        '!insertmacro MUI_UNPAGE_CONFIRM', '!insertmacro MUI_UNPAGE_INSTFILES', '!insertmacro MUI_LANGUAGE "English"',
        'Section "RLC"', 'SectionIn RO', 'SetShellVarContext current', 'SetRegView 64',
        # Remove obsolete files using the previous version's ownership manifest.
        f'ReadRegStr $0 HKCU "Software\\{APP_ID}" "InstallDir"',
        'StrCmp $0 "" previous_removed',
        'IfFileExists "$0\\Uninstall.exe" 0 previous_removed',
        'ExecWait \'"$0\\Uninstall.exe" /S _?=$0\' $1',
        'IntCmp $1 0 previous_removed', 'Abort "The previous RLC version could not be uninstalled."',
        'previous_removed:',
    ]
    for path in files:
        relative = path.relative_to(stage)
        parent = str(relative.parent).replace('/', '\\')
        folder = '$INSTDIR' if parent == '.' else '$INSTDIR\\' + nsis_quote(parent)
        script += [f'SetOutPath "{folder}"', f'File "{nsis_quote(path)}"']
    key = f'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{APP_ID}'
    script += ['WriteUninstaller "$INSTDIR\\Uninstall.exe"',
        f'WriteRegStr HKCU "Software\\{APP_ID}" "InstallDir" "$INSTDIR"',
        f'WriteRegStr HKCU "{key}" "DisplayName" "RLC"',
        f'WriteRegStr HKCU "{key}" "DisplayVersion" "{version}"',
        f'WriteRegStr HKCU "{key}" "Publisher" "RLC contributors"',
        f'WriteRegStr HKCU "{key}" "DisplayIcon" \'$\\"$INSTDIR\\rlc.ico$\\"\'',
        f'WriteRegStr HKCU "{key}" "UninstallString" \'$\\"$INSTDIR\\Uninstall.exe$\\"\'',
        f'WriteRegStr HKCU "{key}" "QuietUninstallString" \'$\\"$INSTDIR\\Uninstall.exe$\\" /S\'',
        f'WriteRegDWORD HKCU "{key}" "NoModify" 1', f'WriteRegDWORD HKCU "{key}" "NoRepair" 1',
        'CreateDirectory "$SMPROGRAMS\\RLC"',
        'CreateShortcut "$SMPROGRAMS\\RLC\\RLC.lnk" "$INSTDIR\\rlc-launcher.exe" "" "$INSTDIR\\rlc.ico"',
        'CreateShortcut "$SMPROGRAMS\\RLC\\Uninstall.lnk" "$INSTDIR\\Uninstall.exe"',
        f'WriteRegStr HKCU "Software\\Classes\\RLC.Media" "" "RLC media"',
        'WriteRegStr HKCU "Software\\Classes\\RLC.Media\\DefaultIcon" "" \'$\\"$INSTDIR\\rlc.ico$\\"\'',
        'WriteRegStr HKCU "Software\\Classes\\RLC.Media\\shell\\open\\command" "" \'$\\"$INSTDIR\\rlc-launcher.exe$\\" $\\"%1$\\"\'',
    ]
    for extension in EXTENSIONS:
        script += [f'WriteRegStr HKCU "Software\\Classes\\.{extension}\\OpenWithProgids" "RLC.Media" ""']
    script += ['SectionEnd', 'Section /o "Desktop shortcut"', 'SetShellVarContext current', 'SetRegView 64',
               'CreateShortcut "$DESKTOP\\RLC.lnk" "$INSTDIR\\rlc-launcher.exe" "" "$INSTDIR\\rlc.ico"',
               f'WriteRegDWORD HKCU "Software\\{APP_ID}" "DesktopShortcut" 1', 'SectionEnd',
               'Section "Uninstall"', 'SetShellVarContext current', 'SetRegView 64',
               f'ReadRegDWORD $0 HKCU "Software\\{APP_ID}" "DesktopShortcut"',
               'IntCmp $0 1 0 desktop_removed desktop_removed', 'Delete "$DESKTOP\\RLC.lnk"', 'desktop_removed:']
    for extension in EXTENSIONS:
        script += [f'DeleteRegValue HKCU "Software\\Classes\\.{extension}\\OpenWithProgids" "RLC.Media"']
    script += ['DeleteRegKey HKCU "Software\\Classes\\RLC.Media"', f'DeleteRegKey HKCU "Software\\{APP_ID}"',
               f'DeleteRegKey HKCU "{key}"', 'Delete "$SMPROGRAMS\\RLC\\RLC.lnk"',
               'Delete "$SMPROGRAMS\\RLC\\Uninstall.lnk"', 'RMDir "$SMPROGRAMS\\RLC"']
    for path in reversed(files):
        relative = str(path.relative_to(stage)).replace('/', '\\')
        script.append(f'Delete "$INSTDIR\\{nsis_quote(relative)}"')
    script.append('Delete "$INSTDIR\\Uninstall.exe"')
    directories = sorted((p for p in stage.rglob('*') if p.is_dir()), key=lambda p: len(p.parts), reverse=True)
    for path in directories:
        relative = str(path.relative_to(stage)).replace('/', '\\')
        script.append(f'RMDir "$INSTDIR\\{nsis_quote(relative)}"')
    script += ['RMDir "$INSTDIR"', 'SectionEnd']
    return '\n'.join(script) + '\n'


def wix_document(stage, version):
    ns = 'http://wixtoolset.org/schemas/v4/wxs'
    ET.register_namespace('', ns)
    def child(parent, tag, **attributes):
        return ET.SubElement(parent, f'{{{ns}}}{tag}', attributes)
    root = ET.Element(f'{{{ns}}}Wix')
    package = child(root, 'Package', Name='RLC', Manufacturer='RLC contributors', Version=version,
                    UpgradeCode=str(NAMESPACE), Scope='perUser', InstallerVersion='500')
    child(package, 'MajorUpgrade', DowngradeErrorMessage='A newer RLC version is already installed.')
    child(package, 'MediaTemplate', EmbedCab='yes')
    child(package, 'Icon', Id='RLCIcon', SourceFile=str(stage / 'rlc.ico'))
    child(package, 'Property', Id='ARPPRODUCTICON', Value='RLCIcon')
    local = child(package, 'StandardDirectory', Id='LocalAppDataFolder')
    programs = child(local, 'Directory', Id='RLCPrograms', Name='Programs')
    install = child(programs, 'Directory', Id='INSTALLFOLDER', Name='RLC')
    directories = {Path('.'): install}
    feature = child(package, 'Feature', Id='Main', Title='RLC', Level='1')
    for index, path in enumerate(sorted(p for p in stage.rglob('*') if p.is_file())):
        relative = path.relative_to(stage)
        for parent in reversed(relative.parents):
            if parent == Path('.') or parent in directories:
                continue
            directories[parent] = child(directories[parent.parent], 'Directory', Id='D' + uuid.uuid5(NAMESPACE, str(parent)).hex, Name=parent.name)
        component_id = f'F{index}'
        component = child(directories[relative.parent], 'Component', Id=component_id, Guid=str(uuid.uuid5(NAMESPACE, relative.as_posix())))
        file_id = 'Launcher' if relative.as_posix() == 'rlc-launcher.exe' else f'File{index}'
        child(component, 'File', Id=file_id, Source=str(path))
        child(component, 'RegistryValue', Root='HKCU', Key=f'Software\\{APP_ID}\\Components', Name=component_id, Type='integer', Value='1', KeyPath='yes')
        child(component, 'RemoveFolder', Id=f'RemoveDir{index}', On='uninstall')
        child(feature, 'ComponentRef', Id=component_id)
    menu = child(package, 'StandardDirectory', Id='ProgramMenuFolder')
    menu_folder = child(menu, 'Directory', Id='RLCMenu', Name='RLC')
    integration = child(menu_folder, 'Component', Id='Integration', Guid=str(uuid.uuid5(NAMESPACE, 'integration')))
    child(integration, 'Shortcut', Id='StartMenu', Name='RLC', Target='[#Launcher]', WorkingDirectory='INSTALLFOLDER', Icon='RLCIcon')
    child(integration, 'RemoveFolder', Id='RemoveMenu', On='uninstall')
    child(integration, 'RegistryValue', Root='HKCU', Key=f'Software\\{APP_ID}', Name='Integration', Type='integer', Value='1', KeyPath='yes')
    child(integration, 'RegistryValue', Root='HKCU', Key='Software\\Classes\\RLC.Media', Type='string', Value='RLC media')
    child(integration, 'RegistryValue', Root='HKCU', Key='Software\\Classes\\RLC.Media\\DefaultIcon', Type='string', Value='"[INSTALLFOLDER]rlc.ico"')
    child(integration, 'RegistryValue', Root='HKCU', Key='Software\\Classes\\RLC.Media\\shell\\open\\command', Type='string', Value='"[#Launcher]" "%1"')
    for extension in EXTENSIONS:
        child(integration, 'RegistryValue', Root='HKCU', Key=f'Software\\Classes\\.{extension}\\OpenWithProgids', Name='RLC.Media', Type='string', Value='')
    child(feature, 'ComponentRef', Id='Integration')
    desktop = child(package, 'StandardDirectory', Id='DesktopFolder')
    shortcut = child(desktop, 'Component', Id='DesktopIntegration', Guid=str(uuid.uuid5(NAMESPACE, 'desktop-integration')),
                     Condition='INSTALLDESKTOPSHORTCUT = 1')
    child(shortcut, 'Shortcut', Id='DesktopShortcut', Name='RLC', Target='[#Launcher]', WorkingDirectory='INSTALLFOLDER', Icon='RLCIcon')
    child(shortcut, 'RegistryValue', Root='HKCU', Key=f'Software\\{APP_ID}', Name='DesktopShortcut', Type='integer', Value='1', KeyPath='yes')
    child(feature, 'ComponentRef', Id='DesktopIntegration')
    return ET.tostring(root, encoding='unicode', xml_declaration=True)


def build_installers(stage, output, version, makensis, wix):
    script = stage.parent / 'rlc.nsi'
    script.write_text(nsis_script(stage, output / f'rlc-{version}-windows-x86_64-setup.exe', version), encoding='utf-8')
    subprocess.run([str(makensis), str(script)], check=True)
    source = stage.parent / 'rlc.wxs'
    source.write_text(wix_document(stage, version), encoding='utf-8')
    subprocess.run([str(wix), 'build', '-arch', 'x64', '-o', str(output / f'rlc-{version}-windows-x86_64.msi'), str(source)], check=True)
