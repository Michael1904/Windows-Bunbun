# periphctl для Windows

![Огляд](docs/overview.png)

Вікно, трей і CLI для AULA F75, Logitech G305 і Logitech G325. C# (WPF + WebView2), сцена — власний WebGL2 без бібліотек.

```
dotnet publish -c Release -o publish     # потрібен .NET SDK 10; запуск: publish\periphctl.exe
periphctl status | list | kb-dump | kb-restore | mouse-dump | mouse-restore | mouse-factory | self-test
periphctl --tray                         # одразу в трей
```

- **F75** — `src/Keyboard.cs`: кабель 258a:010c, приймач 3554:fa09, Bluetooth 3554:fa07. Перед першою зміною все, що є в клавіатурі,
  копіюється в `%APPDATA%\periphctl\f75-backup.bin`; кожен запис перечитується. Модель звіряється до будь-якої команди: ті самі
  USB-номери мають інші клавіатури, а чужі команди можуть їх зіпсувати. Перепрошивки немає навмисно.
  Заряд клавіатура віддає лише через приймач або Bluetooth.
- **G305** — `src/Mouse.cs`, порт `src/hidpp.rs` з [оригінального periphctl](https://github.com/avana7399/periphctl). Запис у пам'ять перемикає мишку на власний профіль; заводський у ROM лишається завжди.
  До першого запису сектори копіюються в `g305-sectors.bin`. G HUB тримає мишку в режимі «керує ПК» і може повертати свої значення.
- **G325** — `src/Headset.cs`, протокол Centurion. Еквалайзер можна лише записати: формат відповіді невідомий, тож програма пам'ятає надіслане.
- `web/models.js` — геометрія, `web/caps.js` — малюнки ковпачків, `web/effects.js` — наближене прев'ю ефектів, `web/data.js` — таблиці клавіш і дій.
- Знімки для розробки: `periphctl --shot тека --steps файл`, рядки `назва|js`.

Джерела протоколів і ліцензії — `THIRD-PARTY.md`.
