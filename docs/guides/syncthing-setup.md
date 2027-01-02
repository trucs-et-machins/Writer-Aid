# Sync with Syncthing, without a cloud

[Syncthing](https://syncthing.net) copies a folder straight from one of your devices to another. There
is no account and no server that keeps your files. Writer Aid puts its encrypted files in such a folder:
Syncthing carries them, and cannot read them. Background: [ADR 0042](../adr/0042-folder-on-the-phone.md).

```mermaid
flowchart LR
    A["Writer Aid on the computer"] <--> F1["folder on the computer"]
    F1 <-->|"Syncthing"| F2["folder on the phone"]
    F2 <--> B["Writer Aid on the phone"]
```

**Good to know first**

- Two devices exchange files only while both are on and Syncthing runs on both. A third device that is
  often on, such as a home computer, helps.
- **"Synced" in Writer Aid means: the files are in the folder on this device.** Look in Syncthing to see
  whether they have reached the other one.
- Syncthing is not a backup. Keep [backups](plaintext-backup.md) as well.
- On a phone you need Android 11 or newer.

## 1. Make the shared folder

1. Install Syncthing on the computer. On Android the original app is no longer made; the one in use is
   **Syncthing-Fork**, from F-Droid.
2. On the computer, make an empty folder, for example `Writer Aid`, and add it in Syncthing.
3. Connect the two devices in Syncthing and share the folder with the phone. There, accept it and choose
   where it goes in the phone's storage, for example `Sync/Writer Aid`.
4. Keep the folder type **Send & Receive** on both sides. Do not put other files in it.
5. Let Syncthing run in the background on the phone: allow it in the battery settings if Android asks.

## 2. The first device

Create your vault there and keep the 24 words safe. Then **Settings → Sync**:

- **Computer:** *A folder*, then choose the folder.
- **Phone:** *Folder on this phone*, then see [the permission](#3-the-permission-on-the-phone).

Wait until Writer Aid says **Synced** and Syncthing says **Up to Date** on both devices.

## 3. The permission on the phone

Syncthing keeps its files in the part of the phone that apps share. To read and write there, Writer
Aid needs Android's permission **All files access**. Android asks for nothing until you choose this place.

| | |
|---|---|
| What Android allows with it | Reading and changing all files in shared storage: photos, downloads, documents |
| What Writer Aid does with it | Shows folder names while you choose, then uses only the folder you chose |
| What it writes there | Only encrypted files with random names. Your vault itself stays inside the app |
| Turning it off | At any time, in Android's settings. Sync stops, nothing is lost |

1. Press **Open Android settings**.
2. Turn on **Allow access to manage all files**. The name can differ a little on your phone.
3. Go back to Writer Aid. If it locked meanwhile, unlock it: you come back to the same step.
4. Open the folder that Syncthing uses. It is marked **Synced by Syncthing**. Press **Use this folder**.

## 4. Every other device

Do not create a vault there. Wait until Syncthing says **Up to Date**. Then choose **Join my existing
vault** and the same folder. Keep the app open until it says **Vault found**, and type the passphrase
of your first device.

## Two devices at once

If you change the same page on two devices before they have met, Writer Aid keeps both versions and shows
the conflict. Files named `sync-conflict` in the folder are Syncthing's way of saying the same: Writer Aid takes them
in by itself. Do not delete or rename anything in the folder by hand.

## When something goes wrong

Your writing is on your device in all these cases, and you can keep writing.

| What you see | What to do |
|---|---|
| **No access** to the sync folder | All files access is off. Press **Open Android settings**, turn it on and come back: sync goes on by itself |
| **Sync is paused to protect your writing** | The folder is empty, renamed, moved or gone, or the memory card is out. Nothing was changed. Put it back, or look in Syncthing, then press **Sync now** |
| "This folder holds part of a vault" | Syncthing is still copying. Wait until it says **Up to Date** |
| "There is no vault there yet" | The same, or it is another folder than on your first device |
| Synced, but the other device shows nothing new | Open Syncthing on both. Are both on, connected and **Up to Date**? |
| A folder is missing from the list | Hidden folders, and `Android/data` and `Android/obb`, cannot be used. Choose another place for it in Syncthing |
| A file could not be synced | Often a file that is still being copied. If it stays, look at the folder in Syncthing |

To stop: **Settings → Sync → Disconnect**, then turn All files access off in Android's settings. The
files in the folder stay, encrypted, until you delete them on every device.
