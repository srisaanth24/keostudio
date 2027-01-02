# Installing KEO Studio

Get the installer from the [Releases page](https://github.com/srisaanth24/keostudiobetaprogram/releases/latest). FFmpeg, the background remover, face finder and both speech models are inside it. The offline translator (1.35 GB) adds itself the first time KEO Studio opens; you can keep editing meanwhile.

| Computer | File | Needs |
|---|---|---|
| Mac | `KEO-Studio-0.17.3-Mac.dmg` | Apple silicon (M1 or newer), macOS 12 or later. Intel Macs are not supported |
| Windows | `KEO-Studio-0.17.3-Windows-Setup.exe` | 64-bit Windows 10 or 11 |

8 GB of memory is enough. Keep about 6 GB of disk space free for the app, the translator, previews and exports.

## Mac

1. Open `KEO-Studio-0.17.3-Mac.dmg`.
2. Drag **KEO Studio** onto **Applications**.
3. Open KEO Studio from Applications. The first time, macOS says it cannot check the app, because it is not signed with a paid Apple developer account. Press **Done**.
4. Open **System Settings > Privacy & Security**, scroll down, and press **Open Anyway** beside KEO Studio. Confirm with your password or fingerprint.

This is needed once. macOS asks separately for the microphone, camera or screen the first time you record.

## Windows

1. Run `KEO-Studio-0.17.3-Windows-Setup.exe`.
2. If Windows shows "Windows protected your PC", press **More info**, then **Run anyway**. It appears because the installer is not signed with a paid certificate, not because Windows found something harmful. Only do this for a file from this project's Releases page; you can check it as shown below.
3. Follow the steps. KEO Studio is then in the Start menu. Double-clicking a project opens it in the window you already have.

The window uses Microsoft WebView2, which Windows 11 and up-to-date Windows 10 already have.

## Is the file the right one?

Each release lists the SHA-256 fingerprint of its files. To see the fingerprint of your download:

```bash
shasum -a 256 ~/Downloads/KEO-Studio-0.17.3-Mac.dmg
```

```powershell
Get-FileHash "$HOME\Downloads\KEO-Studio-0.17.3-Windows-Setup.exe"
```

## Updating

KEO Studio looks for a new version on the Releases page when it opens. Turn that off under Settings > General. Nothing is downloaded until you press Update, and an update that is not signed with the project's own key is refused.

- The automatic check only works while this repository is public. If it is private, download new versions by hand.
- KEO Studio 0.6.0 looks at an older address, and versions before it cannot update themselves. Install 0.17.3 once by hand.

To update by hand, close KEO Studio and install the new version over the old one. Your projects and settings stay.

## Removing it

- Mac: move KEO Studio from Applications to the Trash. Settings are in `~/Library/Application Support/KEO Studio`, previews in `~/Library/Caches/KEO Studio`.
- Windows: Settings > Apps > KEO Studio > Uninstall.

Your projects and original videos are never removed with the app.

## If something goes wrong

| Problem | Try |
|---|---|
| Playback is not smooth | Choose Half or Quarter above the player, or make small copies in Media. Exports still use the originals |
| Tamil or Hindi captions are poor | Choose the language yourself instead of Detect, and check that Settings > Editing > Listen with is on Best quality |
| Captions take long | Settings > Editing > Listen with > Fast |
| The translator did not arrive | It needs 1.35 GB and a connection to huggingface.co once. Settings > Editing shows it and can fetch it again |
| A file is shown as missing | Media storage > Relink |
| Recording does not start on a Mac | System Settings > Privacy & Security > Microphone, or Screen Recording, and allow KEO Studio |
