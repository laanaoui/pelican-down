# Changes

## Not released yet

- Screenshots for the README and the website can be taken in the dark theme: add `--dark` to
  `--screenshot <file> --screen <name>`.

## 1.2.0

### Window
- The top bar is now the window's title bar. Drag it to move the window; double-click it to
  maximise or restore it.
- Windows and Linux: the bar has its own minimise, maximise and close buttons, and the window
  resizes from its edges. macOS: the system's traffic lights stay at the top left of the bar.
- When the window is narrow, the bar hides the speed limit first, then Simple/Advanced.
- The window opens a little larger (1280 × 720).

### Title bar
- **Help** is gone. Its guides, **Cancel shutdown** and **Tell a friend** are no longer in a menu.
- A **Browser add-on** button takes Help's place.
- The theme switch is three icons: a half circle (follow the system), a sun (light) and a moon
  (dark). Settings > General > Look uses the same switch.
- Add download, Add batch, Get site files and Schedule stay at the top of the side list.
- **Menu** is gone from the title bar. Its entries moved:
  - **Add from clipboard** is in the side list, below Add batch.
  - **Import list** and **Export list** are in the side list, below Schedule.
  - **Find...** and **Find next** are under **More** above the list (Ctrl+F, or Cmd+F on macOS, and
    F3 still work).
  - **View** is now the View card in Settings > General: theme, text size, buttons, sorting,
    columns, wide side list, details panel and drop target.
  - **Exit** is the **Quit** button in Settings > General, under the system's card.
- Settings no longer says "Changes apply at once." at the bottom.

### Settings
- Settings > General has a new **Updates** card with the version, **Check for updates**, **About**
  and the switch that looks for new versions.
- **Cancel shutdown** is now in Settings > General, under the system's card.

### Download progress window
- The window fits what it shows: **Hide details** closes the empty space below the buttons, and
  **Show details** or another tab makes it taller again. Its width stays as you set it.

### Website
- About and Settings > General > Updates link to the website,
  https://myominnoo.github.io/pelican-down/, which is also the homepage in the packages.

### All systems
- macOS and Linux: the window comes to the front when a link arrives from the browser or the
  clipboard, as it already did on Windows.
- The close-to-tray setting names the tray on Windows, the Dock on macOS and the taskbar on Linux.
