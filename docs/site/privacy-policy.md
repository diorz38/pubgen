# Privacy Policy — Publication Generator Studio (PGS)

**Effective Date:** December 8, 2026  
**Publisher:** Budi Yunior

Publication Generator Studio (**PGS**) is a desktop page-layout and publication compilation application. This Privacy Policy explains how PGS handles your data, including when you use optional online AI features.

## 1. Local-First Document Processing

PGS processes your documents, spreadsheets, images, and exported PDFs **locally on your device**. The publisher does not upload, view, or store your project files on any server operated by the publisher.

## 2. Local Settings and API Keys

If you configure AI providers in PGS, your provider preferences and user-supplied API keys are stored locally on your device at:

- **Windows:** `%APPDATA%\pubgen-studio\settings.json`
- **Linux / macOS:** `~/.config/pubgen-studio/settings.json` (or `$XDG_CONFIG_HOME/pubgen-studio/settings.json`)

The publisher does not collect, transmit, or have access to your locally stored API keys.

## 3. Optional Online AI Features

PGS includes optional AI features that **only send data over the network when you explicitly initiate them**:

- **AI Translation:** When you run AI translation, the selected text and translation prompts are sent directly to the provider you choose:
  - **Groq** (`api.groq.com`) using your API key
  - **Custom OpenAI-compatible endpoint** configured by you
  - **Local AI server** (such as `localhost:11434`), which keeps data on your own machine
  - **Simentor Managed AI** (if you choose to sign in and use the managed service)
- **AI Cover Generation:** When you generate a cover using online AI, your cover prompt and generation parameters are sent to **Cloudflare Workers AI** (`api.cloudflare.com`) using your credentials, or to **Simentor Managed AI** if signed in.

Data sent to third-party AI providers is handled under those providers' respective privacy policies and terms of service.

## 4. Telemetry, Analytics, and Advertising

PGS does **not** include third-party advertising SDKs, does **not** track your usage across apps or websites, and does **not** collect background analytics or telemetry.

## 5. Data Retention and Deletion

Because your documents, settings, and API keys are stored locally on your device, you can delete them at any time by removing your project files and deleting the `pubgen-studio` configuration folder. If you use a third-party AI provider or Simentor Managed AI, data retention on their servers is governed by that provider's policy.

## 6. Changes to This Policy

This Privacy Policy may be updated from time to time to reflect changes in PGS features or legal requirements. Updates will be posted on this page with a revised effective date.

## 7. Contact

If you have questions about this Privacy Policy, please contact:

- **Publisher:** Budi Yunior
- **GitHub:** [https://github.com/diorz38/pubgen/issues](https://github.com/diorz38/pubgen/issues)
- **Email:** [budi.yunior@hotmail.com](mailto:budi.yunior@hotmail.com)
