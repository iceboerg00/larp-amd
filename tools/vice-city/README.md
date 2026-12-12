# Vice City UI and key presets for LARP AMD 4.7

![Play page with the sunset skyline, GTA VI logo and pink Play button](https://raw.githubusercontent.com/bizzlebug/larp-vice-city-ui/v1.1.0/preview.png)

An unofficial Windows launcher theme with a Miami skyline, purple backgrounds and pink accents. Requires the [original AMD 4.7 Windows release](https://github.com/iceboerg00/larp-amd/releases/tag/amd-4.7). The installer checks the original launcher SHA-256 before applying changes.

## Keyboard and mouse controls

![Controls page with GTA V PC and LARP Classic presets](https://raw.githubusercontent.com/bizzlebug/larp-vice-city-ui/v1.1.0/controls.png)

Open **Controls** and select **GTA V PC** or **LARP Classic**. Click a binding and press the new key or mouse button. Use **+** for alternatives where supported, **Delete** to clear a slot and **Discard** to cancel unsaved changes. Search by action or key name, such as `NUM8`. Select **Save** and restart the game.

The GTA V-inspired preset covers 44 entries including menus, puzzles and flight. Use Shift to sprint, Space to jump or handbrake, F to enter vehicles, E for D-pad Right interactions or the horn, and H for headlights. With Num Lock on, use Num 8/5 for pitch and Num 4/6 for roll.

LARP shares some actions across controller buttons. R sends the contextual X action and cannot guarantee a dedicated reload. Primary mouse triggers remain game-controlled. Presets enable keyboard driving. Installation alone leaves your controls untouched. Back up `controls.ini` before saving a preset if you want to recover custom mappings later. Restoring the launcher keeps saved controls.

## Upgrading from 1.0

Run the old restore command below **before** replacing the vice-city folder. Then install 1.1 as described below.

## Install

1. Finish any shader build and close the launcher.
2. [Download the theme ZIP](https://github.com/bizzlebug/larp-vice-city-ui/releases/download/v1.1.0/Vice-City-UI-1.1.0.zip). Extract the entire `vice-city` folder next to `launcher.cmd`. Keep that folder there for the artwork.
3. Open PowerShell in the folder containing `launcher.cmd` and run

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\vice-city\theme.ps1
```

Open `launcher.cmd` as usual. The installer saves the original as `bin\launcher2.ps1.vice-original`.

## Restore before updating

Close the launcher and run this from the same directory.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\vice-city\theme.ps1 -Restore
```

After a successful restore you can remove the vice-city folder. The restore guard stops if the launcher changed since installation. For a newer release use the launcher from its own release archive.

## Credits

Based on the [LARP AMD launcher](https://github.com/iceboerg00/larp-amd). Theme code under GPLv3. Sunset generated with OpenAI. GTA VI logo and trademarks belong to their respective owners. Unofficial fan project.
