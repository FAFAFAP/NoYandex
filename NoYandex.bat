@echo off
chcp 65001 >nul
title NoYandex - Полное удаление Yandex Browser

:: --- АВТОМАТИЧЕСКИЙ ЗАПРОС ПРАВ АДМИНИСТРАТОРА ---
>nul 2>&1 "%SYSTEMROOT%\system32\cacls.exe" "%SYSTEMROOT%\system32\config\system"
if '%errorlevel%' NEQ '0' (
    goto UACPrompt
) else ( goto gotAdmin )

:UACPrompt
    echo Set UAC = CreateObject^("Shell.Application"^) > "%temp%\getadmin.vbs"
    echo UAC.ShellExecute "%~s0", "", "", "runas", 1 >> "%temp%\getadmin.vbs"
    "%temp%\getadmin.vbs"
    exit /B

:gotAdmin
    if exist "%temp%\getadmin.vbs" ( del "%temp%\getadmin.vbs" )
    pushd "%CD%"
    CD /D "%~dp0"
:: ----------------------------------------------------

echo ========================================================
echo             NoYandex - Удаление Yandex Browser
echo ========================================================
echo.

echo [1/4] Завершение всех процессов Yandex Browser...
taskkill /f /im browser.exe >nul 2>&1
taskkill /f /im yandex.exe >nul 2>&1
taskkill /f /im service_update.exe >nul 2>&1
taskkill /f /im yandex_browser_installer.exe >nul 2>&1
timeout /t 2 >nul

echo [2/4] Удаление файлов и папок программы....
:: Удаление профилей и файлов из пользовательских папок
if exist "%LOCALAPPDATA%\Yandex" (
    echo Удаление: %LOCALAPPDATA%\Yandex
    rd /s /q "%LOCALAPPDATA%\Yandex" >nul 2>&1
)
if exist "%APPDATA%\Yandex" (
    echo Удаление: %APPDATA%\Yandex
    rd /s /q "%APPDATA%\Yandex" >nul 2>&1
)

:: Удаление общих файлов программы (если установлена для всех пользователей)
if exist "%PROGRAMFILES%\Yandex" (
    echo Удаление: %PROGRAMFILES%\Yandex
    rd /s /q "%PROGRAMFILES%\Yandex" >nul 2>&1
)
if exist "%PROGRAMFILES(X86)%\Yandex" (
    echo Удаление: %PROGRAMFILES(X86)%\Yandex
    rd /s /q "%PROGRAMFILES(X86)%\Yandex" >nul 2>&1
)

echo [3/4] Очистка записей в системном реестре...
reg delete "HKCU\Software\Yandex" /f >nul 2>&1
reg delete "HKLM\SOFTWARE\Yandex" /f >nul 2>&1
reg delete "HKLM\SOFTWARE\WOW6432Node\Yandex" /f >nul 2>&1

:: Очистка веток деинсталляции
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser" /f >nul 2>&1
reg delete "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser" /f >nul 2>&1
reg delete "HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser" /f >nul 2>&1

echo [4/4] Удаление ярлыков с рабочего стола...
if exist "%PUBLIC%\Desktop\Yandex.lnk" del /f /q "%PUBLIC%\Desktop\Yandex.lnk" >nul 2>&1
if exist "%USERPROFILE%\Desktop\Yandex.lnk" del /f /q "%USERPROFILE%\Desktop\Yandex.lnk" >nul 2>&1

echo.
echo ========================================================
echo      Yandex Browser и его следы успешно удалены!
echo ========================================================
pause
