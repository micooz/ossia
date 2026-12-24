@echo off
setlocal
if not "%~1"=="plugin" exit /b 1
if defined OSSIA_TEST_CLAUDE_LOG (
    set "root=%CLAUDE_CONFIG_DIR%"
    set "log=%OSSIA_TEST_CLAUDE_LOG%"
    set "version=%OSSIA_TEST_CLAUDE_VERSION%"
    set "source=ossia-claude"
) else (
    set "root=%WORKBUDDY_CONFIG_DIR%"
    set "log=%OSSIA_TEST_WORKBUDDY_LOG%"
    set "version=%OSSIA_TEST_WORKBUDDY_VERSION%"
    set "source=ossia-workbuddy"
)
if not "%root%\"=="%~dp0" exit /b 1
>>"%log%" echo %*
if "%~2"=="list" (
    if exist "%root%\plugin-list.json" (type "%root%\plugin-list.json") else (echo [])
    exit /b 0
)
if "%~2"=="marketplace" goto %~3
if "%~2"=="install" goto install
if "%~2"=="uninstall" goto uninstall
exit /b 1
:add
if not exist "%root%\plugins" mkdir "%root%\plugins"
set "market=%~4"
>"%root%\plugins\known_marketplaces.json" echo {"%source%":{"installLocation":"%market:\=/%"}}
exit /b 0
:install
if exist "%root%\fail-once" (
    del "%root%\fail-once"
    exit /b 1
)
set "cache=%root%\plugins\cache\%source%\ossia\%version%"
if not exist "%cache%" mkdir "%cache%"
>"%root%\plugin-list.json" echo [{"id":"%~3","scope":"user","enabled":true,"version":"%version%","installPath":"%cache:\=/%"}]
exit /b 0
:remove
del "%root%\plugins\known_marketplaces.json"
:uninstall
if exist "%root%\plugin-list.json" del "%root%\plugin-list.json"
exit /b 0
