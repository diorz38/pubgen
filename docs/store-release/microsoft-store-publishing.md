# Publishing Publication Generator Studio (PGS) to the Microsoft Store

This guide walks through registering a Microsoft Partner Center developer account and publishing **Publication Generator Studio (`pgs.exe`)** as an MSIX package on the Microsoft Store.

---

## Part 1: Register a Microsoft Developer Account

1. **Go to Microsoft Partner Center:**
   Open [https://partner.microsoft.com/dashboard](https://partner.microsoft.com/dashboard) and sign in with the personal Microsoft account you want to own the app.
2. **Choose Account Type — Individual:**
   - Select **Individual** (for solo developers publishing under your personal name, **Budi Yunior**).
   - Microsoft offers zero-fee individual registration in supported regions (or a one-time individual registration fee depending on country/program).
3. **Complete Profile & Identity Verification:**
   - Enter your legal name (**Budi Yunior**), country/region, address, phone number, and support email (`budi.yunior@hotmail.com`).
   - Complete the identity verification step if prompted (Microsoft may ask for government ID verification before your first Store submission goes live).
4. **Accept the App Developer Agreement** and finish onboarding into **Windows & Xbox → Overview**.

---

## Part 2: Reserve Your App Name & Get Store Identity Values

1. In Partner Center, go to **Apps and games → New product → MSIX or PWA app**.
2. **Reserve an app name** (for example: `Publication Generator Studio`).
3. Once created, open **Product management → Product Identity** in the left sidebar and copy these two values:
   - **Package/Identity/Name** (e.g., `12345BudiYunior.PublicationGeneratorStudio`)
   - **Package/Identity/Publisher** (e.g., `CN=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX`)
   - **Publisher Display Name** (should match **Budi Yunior**)

---

## Part 3: Publish the Privacy Policy Page

Microsoft Store requires a live Privacy Policy URL because PGS has optional online AI features.

1. Verify your contact details in [docs/site/privacy-policy.md](../site/privacy-policy.md).
2. Push your changes to `main` (or `pubgen-0.8.X`) so [.github/workflows/deploy-pages.yml](../../.github/workflows/deploy-pages.yml) deploys the VitePress site to GitHub Pages.
3. Confirm the live URL loads in a browser:
   `https://diorz38.github.io/pubgen/privacy-policy.html`

---

## Part 4: Build the Store MSIX Package

The repository includes Store-specific gating (`--features store`) and an MSIX packaging script:
- Disables `craft-update` self-updates (Microsoft Store manages updates).
- Skips startup `HKCU` registry writes (`.pubgen` file association is declared in [AppxManifest.xml.in](../../packaging/windows/msix/AppxManifest.xml.in)).
- Replaces upstream ArtCraft marks/links in the UI with **Publication Generator Studio** branding.
- Sets `CompanyName` to **Budi Yunior** in [apps/pubgen-studio/build.rs](../../apps/pubgen-studio/build.rs).

Run the packaging script from the repository root in PowerShell, passing your Partner Center **Identity Name** and **Publisher**:

```powershell
powershell -ExecutionPolicy Bypass -File packaging/windows/package-msix.ps1 `
  -Arch x64 `
  -Publisher "CN=YOUR-PARTNER-CENTER-GUID" `
  -IdentityName "YOUR-RESERVED-IDENTITY-NAME"
```

> **Tip:** If you already compiled `pgs.exe` with `--features store` and only need to re-pack with your real Partner Center IDs, add `-SkipBuild`.

The output package is written to:
`dist/release/pgs-<version>-windows-x64.msix`

*(You do **not** need to buy an Authenticode certificate for MSIX Store submission—Microsoft signs the MSIX with the Store certificate during certification.)*

---

## Part 5: Create & Submit Your Store Listing

1. In Partner Center, open your app and click **Start your submission**.
2. **Pricing and availability:**
   - Choose **Free** (or set your price), target markets, and visibility.
   - Under **Device families**, check **Windows Desktop**.
3. **Properties:**
   - **Category:** *Productivity* or *Graphics & design*.
   - **Privacy policy URL:** `https://diorz38.github.io/pubgen/privacy-policy.html`.
   - **Support contact:** `budi.yunior@hotmail.com`.
4. **Age ratings:**
   - Complete the IARC questionnaire. Note that user-initiated AI features send prompts to external AI services when configured by the user.
5. **Packages:**
   - Upload `dist/release/pgs-<version>-windows-x64.msix`.
   - Confirm Partner Center validates the manifest (`Publisher`, `Name`, `Version`, and `runFullTrust` capability).
6. **Store listings (English / Indonesian, etc.):**
   - Add app description, key features, **at least 1 desktop screenshot** (1366×768 or higher recommended), and app icon/promotional images.
7. **Submission options / Notes for certification:**
   - Mention that PGS is a local-first desktop publishing application, and that online AI features (Groq / Cloudflare / Simentor) are optional and user-initiated.
8. Click **Submit to the Store**. Certification typically takes 1–3 business days.

---

## Part 6: Releasing Future Updates

1. Bump `[workspace.package] version` in [Cargo.toml](../../Cargo.toml) (MSIX uses a 4-part numeric version like `0.23.0.0`, which must be strictly higher than the previous Store version).
2. Rebuild the `.msix` using `packaging/windows/package-msix.ps1` with the same `-Publisher` and `-IdentityName`.
3. Create a new submission in Partner Center, upload the new `.msix`, update release notes, and submit.
4. Once certified, the Microsoft Store app on users' PCs downloads and installs the update automatically.

> **Portable / Non-Store Releases:** Standard builds without `--features store` (e.g., via [packaging/windows/package.ps1](../../packaging/windows/package.ps1)) continue to work independently for portable ZIP distributions.
