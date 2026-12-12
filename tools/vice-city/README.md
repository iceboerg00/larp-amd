# Vice City sunset theme for LARP AMD 4.7

![Play page with the sunset skyline, GTA VI logo and pink Play button](https://raw.githubusercontent.com/bizzlebug/larp-vice-city-ui/v1.0.0/preview.png)

An unofficial Windows launcher theme with a Miami skyline, purple backgrounds and pink accents. Requires the [original AMD 4.7 Windows release](https://github.com/iceboerg00/larp-amd/releases/tag/amd-4.7). The installer checks the original launcher SHA-256 before applying changes.

## Install

1. Finish any shader build and close the launcher.
2. [Download the theme ZIP](https://github.com/bizzlebug/larp-vice-city-ui/releases/download/v1.0.0/Vice-City-4.7.zip). Extract the entire `vice-city` folder next to `launcher.cmd`. Keep that folder there for the artwork.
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
