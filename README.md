# Nook

Nook brings your coding agents into one Windows chat. Ask up to six agents to compare approaches, then let one builder edit the project. You can also message an agent privately or pin a tiny team widget above your editor.

![Nook's AI Lab with six demo agents connected in Orbit view](lab-preview.png)

Built in Rust with Win32 and GDI. Install and sign in to the agents you want to use separately. Nook does not include model accounts or credits.

## Build for Windows

Install current stable Rust for Windows MSVC, Visual Studio C++ Build Tools and the Windows SDK. From a terminal in the cloned folder, run

```powershell
cargo test --locked --release
cargo build --locked --release
.\target\release\nook.exe
```

Start with a test folder you trust. Read [Privacy](#privacy) before sharing project files with providers.
## Getting started

1. Open Nook.exe and choose your project folder on the top bar. Open folder shows it in Explorer.
2. Open Contacts. Seat up to six agents or choose Message for a separate one-on-one thread. A star pins a contact to the first page. Click the pet to pick one of twelve looks or import an icon. Use the role menu to assign a perspective.
3. Choose Discuss for ideas or Build to have the first available builder implement the request. Codex, OpenCode and Claude support building. Check the builder shown below the editor. Each participant sees recent messages and earlier ideas in the current round. With one participant Nook skips the extra discussion round.
4. Press Enter to send or Shift + Enter to add a line. Load text inserts a UTF-8 file. Prompts offers starters and a local saved preset. Reuse last prompt retrieves a long prompt after sending.
5. Use Stop to terminate local work. Already submitted requests can still be processed or billed. Files already changed are not rolled back.

## Views

- **AI Lab** has five decorative animated fields. Click an agent node to change its appearance, role, seat or conversation. Click each of the four widget panels to change its data. Charts use current thread history. Timing measures intervals between messages, including waits. Memory samples Windows private process bytes for the host only. It does not count external agent or model processes. These are not token use or cost estimates.
- **Room** has animated pets and movable speech bubbles. Drag the bubbles or use the reset arrow. Speech previews are shortened. Chat displays previews of very long messages.
- **Contacts** shows detected tools and models. Detection does not verify login. Select Rescan after changing installations. A direct chat has separate local history and drafts. It can still use the same project folder as the room. Click Room in the chat header to return.
- **Style** adjusts scene, accent, lighting, wallpaper, pet size, motion, density, chat width, labels, speech and startup behavior. Low power sets still motion and light detail. Use a local PNG, JPEG, BMP, WebP or ICO under 32 MiB and up to 8192 pixels per dimension for customization. Keep the image at its original path.
- **Widget** puts the room above other windows. Expand restores the dashboard. The widget can display private replies on your desktop.

## Files and providers

Attach local files or drag and drop them into the window. Paste a Windows bitmap or copied files with Ctrl+V. The attachment menu removes pending files. UTF-8 text and code in supported formats up to 4 MiB are shared as text. Pictures go to Codex and OpenCode models identified by the -vl- marker. Install FFmpeg and FFprobe on PATH for up to six silent video frames. Other participants receive file names. The builder gets the original local paths. File formats, context length and tool support vary by provider. Some CLI tools use Windows command-line arguments and have a smaller prompt limit.

The scanner checks PATH, common per-user tool locations, npm wrappers, the installed Codex app, OpenCode models and local model servers on ports 11434, 1234 and 8080. Sign into CLIs separately. Nook can also read API-key and model environment variables for supported services. No keys are bundled. The primary Rust program does not require Node. Some external CLIs use it.

## Privacy

Only work in trusted folders and keep backups. Review the entire selected team before sending. Cloud providers can receive prompts, recent chat, previous replies, attachment contents and project information. A discussion prompt requests no edits but is not a security boundary. CLIs may execute commands or read local files under your Windows account. Their own permissions and data retention apply. Masking known secret formats does not catch every credential, image or path.

Native history and preferences use %APPDATA%\NookNative\rooms.json in plain text. If missing, the native app reads the original Nook rooms file once as a starting point. The original file stays separate. Changes do not synchronize. Drafts are in memory only. Clear affects the current native thread. Pasted bitmaps are kept under %APPDATA%\NookNative\Pasted files. Local history keeps the latest 250 messages per thread.

## Build from source

Use current stable Rust for Windows MSVC, Visual Studio C++ Build Tools and the Windows SDK. From PowerShell in this folder run:

    cargo test --locked --release
    ./release.ps1

The release script remaps user-profile build paths and copies the unsigned Windows executable to Nook.exe. The bundled room.bgra contains a 400 by 300 background and twelve 64 by 54 pets. It and nook.ico are compiled into the executable. Keep Cargo.lock for reproducible dependency selection.

The ignored live_team test sends synthetic messages to Codex and OpenCode and requests a file in a temporary project. It uses real accounts and may consume credits. All default tests are offline. To generate local UI previews, set NOOK_PREVIEWS to 1 before running the dashboard test. Only publish reviewed source files. Do not include local test outputs, history or personal images.

ISC license. Third-party dependencies and model services retain their own licenses and terms.
