# Sync with Nextcloud, Koofr or another service

Writer Aid can keep your devices in step without Dropbox. You need one place that all your
devices can reach. Only encrypted files with random names go there: the service cannot read
your writing. Background: [ADR 0041](../adr/0041-webdav-places.md). For Dropbox, see
[Dropbox setup](dropbox-setup.md).

| Place | Good for | You need |
|---|---|---|
| **Nextcloud** | Your own server, or one from a school, a club or a host | Its address |
| **Koofr** | A free account when you have no server | Your e-mail address and an app password |
| **Other WebDAV** | Another service that offers WebDAV, a common way to reach files | Address, user name, app password |

An **app password** is a second password that you make for one app. Your own password stays
with you, and you can withdraw the app password at any time.

## The first device

Create your vault first and keep the 24 recovery words safe. Then open **Settings, Sync** and
press **Connect** next to a place.

### Nextcloud

1. Type the address you open in your browser, for example `cloud.example.org`. Press
   **Open Nextcloud**.
2. Your browser opens. Press **Log in**, sign in, then press **Grant access**.
3. Go back to Writer Aid. It connects by itself.

You have 20 minutes. If the browser did not open, copy the address under **The browser did not
open?** into any browser. **Open the page again** shows the same page once more.

If signing in with the browser does not work, choose **Use an app password instead**. In
Nextcloud on the web, open **Settings**, then **Security**. Under **Devices & sessions**, make an
app password. Copy the user name and the app password it shows into Writer Aid.

### Koofr

Not tried with a real Koofr account yet. Writer Aid tests it when you connect, and says so if it
cannot be used safely.

1. In Koofr on the web, open **Preferences**, then **Password**.
2. Under **App passwords**, make one named "Writer Aid".
3. In Writer Aid, type the e-mail address of your Koofr account and paste the app password. Not
   the password you sign in with.

### Another service

Look in the settings or the help of your service for its WebDAV address. Type it with your user
name and an app password. Some services offer WebDAV only on a paid plan.

Writer Aid tests every service before it uses it, with a few small files that it deletes again.
If the service can overwrite a newer version without telling, Writer Aid does not use it.

## Every other device

Wait until the first device says **Synced**. Do not create a vault on the others.

1. Choose **Join my existing vault**.
2. Choose the same place, with the same account. Make a new app password for each device, so
   you can withdraw one without stopping the others.
3. Keep the app open until it says **Vault found**. Then type the passphrase of the first device.

## Move to another place

For example from Dropbox to Nextcloud. Nothing is deleted in the old place.

1. Wait until every device says **Synced**.
2. On one device, open **Settings, Sync** and choose **Move to another place…**, then **Choose the
   new place**. Writer Aid syncs once more first.
3. If something could not come along, it says so. Best is to press **Stop here**, let every device
   sync, and try again.
4. Connect the new place. This device fills it with the whole vault. Wait for **Synced**.
5. On each other device, do the same and choose the same new place.

Keep the old place until every device has moved. A device you forgot keeps its pages, and they are
merged when you move it too. While some devices use the old place and some the new one, they do
not see each other's changes.

## A server at home

The address must start with `https://`, and the server needs a certificate that every device
accepts. A certificate you made yourself is refused. Two common ways to get a good one, both free:

- **Let's Encrypt**, if your server has its own name on the internet. Many Nextcloud packages can
  set it up for you.
- **Tailscale**, a private network between your devices. It can give your server a name and a
  certificate without opening it to the internet.

There is no "connect anyway": somebody between you and the server could then take your password.
Your devices sync only while they can reach the server. **From a phone** the address must also work
outside your home network: Android 17 keeps apps away from addresses that exist only at home.

## What an app password can open

An app password opens **the whole account**, not only the folder "Writer Aid". Writer Aid uses only
that folder, and keeps the app password encrypted on your device. With Dropbox, by contrast, the app
can open only its own folder. If that matters to you, make an account just for Writer Aid.

To withdraw one, for example after you lose a device:

| Place | Where |
|---|---|
| Nextcloud | **Settings, Security, Devices & sessions**: remove the entry for that device |
| Koofr | **Preferences, Password, App passwords**: remove the one you made |
| Another service | Where you made it |

**Disconnect** in Writer Aid makes this device forget the app password. If you connected Nextcloud
through the browser, it also withdraws it there, as long as the vault is open and the server can be
reached. In all other cases, and after **Forget this vault**, remove it yourself as above.

## When something goes wrong

| What you see | What to do |
|---|---|
| **Connect again** | The service did not accept the sign-in. Perhaps the app password was withdrawn. Open **Settings, Sync** and connect again with the same account. Until then sync waits, because many wrong tries can block your address |
| **No room left** | The account is full. The files that do not fit wait on your device, the others sync. Make room there, or in its trash, then press **Sync now** |
| **Sync is paused to protect your writing** | The folder "Writer Aid" is empty or gone. Nothing was changed on your device. Look for the files on the website of the service, also among the deleted ones. When they are back, press **Sync now** |
| "This service can overwrite a newer version without telling" | Writer Aid cannot use this service safely. Choose another place |
| The certificate is refused | See [a server at home](#a-server-at-home) |
| The address is refused | It must start with `https://`. Copy it from the help of your service |
| "There is no vault there yet" | The first device has not synced there. Check that it says **Synced**, and that both use the same account |
| Offline | Your changes wait safely on this device. Check the internet, or whether the server is on |
| The 20 minutes are over | Press **Open Nextcloud** again |

You can keep writing in all these cases: your words are on your device.

Services can keep deleted files for a while. An encrypted copy of something you deleted in the app
can stay in their trash. It stays encrypted.
