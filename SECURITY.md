# Security

Please report a security problem privately: [open a private report](https://github.com/Ftoy99/dynb/security/advisories/new). Do not open a public issue for it.

Only the newest release gets fixes.

## Check a download

Linux downloads and release tags are signed with the DynB release key, and the in-app update refuses a release that is not. (`CHANNEL=main` follows the newest source code instead, without this check.) The Windows zip is not signed.

From the release after 1.3.0 on, you can also check that a Linux or Windows file was built by GitHub from this source code:

```sh
gh attestation verify <file> -R Ftoy99/dynb
```
