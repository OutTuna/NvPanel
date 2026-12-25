# NvPanel

Неофициальная панель управления NVIDIA

![скрин](docs/window.png)

## Что умеет

Все что и обычная панель, кроме DSR, Surround, чересстрочных разрешений и выбора процессора PhysX (но кому он нужен в нынешних реалиях?)

## Сборка

Нужен Rust `stable-x86_64-pc-windows-gnu`

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

exe будет в `target\release`. 


Проверенно на Windows 11 и RTX 5070

## Если что-то сломалось

- сделал что-то не то в 3D: Файл → Восстановить профили из файла, бэкапы лежат в `%LOCALAPPDATA%\NvPanel\backups`
- пропала картинка после смены разрешения: 15 секунд, и само вернется
- цвет не меняется: завис драйвер, жми `Win+Ctrl+Shift+B`
