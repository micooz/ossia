# Feedback and community

When you open **Settings → About**, Ossia shows the verified channel list
cached for the selected download source. If no verified copy is available,
Ossia shows the built-in website and GitHub links.

Ossia refreshes the list every five minutes while About is visible.
Minimizing or hiding the window pauses refreshes. When the window returns,
Ossia refreshes once if the previous interval has elapsed. Reopening About
within that interval reuses the list for the selected source.
Each QR code loads on first use. The window reuses the verified image
until its content hash changes or the channel disappears. Expiry still hides
the channel immediately.

A newer, verified list replaces the entire previous list. If the request
fails, Ossia keeps the current list.
Changing the download source loads that source's list. Ossia never switches
sources automatically.

## Update a QR code or link

Run these commands from the repository root. For WeChat, confirm the group
name and expiry time in WeChat first. Use a PNG containing only the QR code
and its white margin. The file must be at most 1 MiB and no more than 2048
pixels on either side.

```sh
pnpm community list
pnpm community update wechat --image ~/Downloads/wechat.png --expires-in 7d
pnpm community validate
```

The seven days start when you run the command. Use whole days or hours, such
as `7d` or `24h`. If you know the actual expiry time, use
`--expires-at 2027-01-02T00:00:00+08:00` instead. Replacing only the image
keeps the existing expiry time. Rebuilding the site never extends it.

To change a link, pass the channel ID and its new HTTPS URL.

```sh
pnpm community update website --url https://ossia.apporz.com/
```

Omit `label` to display the URL without the trailing slash on a bare domain.
The build supplies this label to clients. The update command also converts
labels matching the old address to automatic labels. Custom labels such as
`GitHub` stay unchanged.

Keep previous PNGs in `community/images/` until their original expiry. Each
Pages build includes those files for users with cached lists. An old image
without an expiry stays available until you remove the file. Removing a
file early can break a cached invitation.

Review the configuration and new images together before committing them.
**Published images are public.** Expiry hides the channel in Ossia. Copies
can remain in Git history, on mirrors and in local caches.

## Add, reorder or remove channels

Edit [community.json](community.json) and increment `revision` manually.
The `update` command increments it automatically. After merging changes,
check that the revision still exceeds the previous revision on `main`.

The list supports up to 64 channels in display order. Give each channel a
unique `id`, a `type` and a `title`. Supply both `zh-CN` and `en-US` for
the title and any optional `description`, `name` or `hint`. IDs must match
`^[a-z][a-z0-9-]{0,63}$`. Each text field accepts up to 512 UTF-16 code units
and must contain a non-whitespace character.

| Type     | Required fields                                    | Display                                                                                                                           |
| -------- | -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `link`   | An HTTPS `url` string without embedded credentials | Opens the link in the default browser.                                                                                            |
| `qrcode` | `image`                                            | Loads the image when the user opens the popover. Optional `name` and `hint` provide an accessible dialog name and image alt text. |

For a new QR channel, add its other fields first. Run `pnpm community update`
with the new ID and `--image` to generate the image path.

Both types accept optional `startsAt` and `expiresAt` values in ISO 8601
format with a time zone. The channel appears at the start time and disappears
at the expiry time. The CLI and CI warn about channels that have expired or
will expire within 48 hours. These warnings do not block publication.

## Publish and verify both sources

On `main`, [Deploy website](../.github/workflows/pages.yml) signs the directory
with Ed25519 and verifies the signature before packaging the directory and
its images in the same GitHub Pages deployment.

The build checks configuration changes on the first-parent history of
`main` starting with the commit that introduced the publishing script.
Before signing and before updating the mirror, CI verifies the signed lists
on both sources. A higher published revision or a different payload at the
same revision blocks publication. An identical retry is safe. HTTP 404
allows an initial deployment.

If Cloudflare asks the CI runner to complete a browser challenge on the
official domain, CI checks that the last successful Pages deployment is on
the verified first-parent history. After deployment it checks the signed
directory and images in the exact Pages artifact against the build digests.
This verifies the deployment package, not public CDN availability. Check
the official URL separately when the log reports a challenge. Other HTTP
failures and invalid signatures still stop publication.

1. After deployment, the workflow downloads the images and signed directory
   from the official source at `https://ossia.apporz.com` and checks their
   SHA-256 digests against the build.
2. It uploads each image to COS and verifies the public copy at
   `https://ossia-releases.maisow.com` before uploading and verifying the
   signed directory. Both sources serve `/community/community.json`.
3. Select each source in **Settings → About**. Check the links, group name
   and expiry time. Scan the QR code in WeChat to confirm the destination.

If the mirror job fails, the official source may already be current. Check
the failing path in the workflow log. For stale CDN responses, wait for the
cache to refresh and rerun the failed job. If a newer configuration has
landed, run the workflow on the latest `main`.

### Signed directory format

The published file contains Base64-encoded `payload` and `signature` fields.
Verify the signature over the exact bytes obtained by decoding `payload`
before parsing the UTF-8 JSON. Schema version 1 uses Unix timestamps in
milliseconds. Each image path, `images/<SHA-256>.png`, includes the digest
of the PNG bytes.

Ossia tracks revisions separately for each source. It keeps the cached list
when a response has the same or a lower revision. To restore earlier content,
publish it with a higher revision.

## Manage the signing key

The GitHub Actions secret `OSSIA_COMMUNITY_SIGNING_KEY` holds the Ed25519
private key in PKCS#8 PEM format. Ossia embeds [public.pem](public.pem) to
verify signatures. The build stops if the signature fails verification.
Keep the private key out of the repository and logs.

- **Routine updates.** Keep the existing secret when replacing QR codes or
  changing channels.
- **Planned rotation.** Keep the old secret and store the new key under a
  different name. First release a client that trusts both public keys. The
  current client accepts one public key and one signature. To keep older
  clients receiving updates, extend the format to support two signatures
  while preserving the original signature field for those clients.
- **Lost private key.** Existing signatures remain valid. If the only copy
  is lost, generate a new pair and release a client that trusts the new
  public key. Changing the repository file alone cannot update installed
  clients.
- **Compromised private key.** Stop signing with it immediately and release
  a client that removes trust in the compromised key.
