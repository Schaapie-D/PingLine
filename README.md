# PingLine
A simple, cross-platform, TUI-based notification manager.
![Showcase](showcase.gif)

> [!NOTE]
> Rewritten in Rust!

## Features
- TUI-based
- Cross-platform
- Notifications from multiple sources
- Images from posts
- Lightweight and fast

## Supported notification sources
- Youtube
- Twitter
- Bluesky
- Tumblr
- Time
- Timer
- RSS 1.0 and 2.0
- Atom 1.0

## Installation
### Releases
Pre-built binaries are available in the GitHub Releases tab.

### Build from source
```
git clone https://github.com/Schaapie-D2/PingLine.git
cd PingLine/src
cargo run
```

## Usage
For adding new notifiers:
```
newnotifier <type> <id>
```
Examples:
```
newnotifier youtube FavoriteYoutuber
newnotifier time WorkTime
```
Run `help` inside the application to see all commands.

# Roadmap
- [ ] More notification sources
- [ ] More customization