@echo off
setlocal
set "CARGO_TARGET_DIR=%LOCALAPPDATA%\DragDropPaths\target"
pushd "%~dp0" || goto fail

where pnpm >nul 2>&1
if errorlevel 1 (
  echo pnpm was not found. Install Node.js, pnpm and Rust, then try again.
  popd
  goto fail
)

if not exist "node_modules\.modules.yaml" (
  echo Installing dependencies...
  call pnpm install --frozen-lockfile
  if errorlevel 1 (
    popd
    goto fail
  )
)

echo Starting the development app. Keep this window open for hot reload.
call pnpm tauri dev
if errorlevel 1 (
  popd
  goto fail
)
popd
exit /b 0

:fail
echo.
echo Could not start the development app. See the messages above.
pause
exit /b 1
