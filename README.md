# G8Way

**G8Way** — нативное кроссплатформенное приложение на **Rust + Rune** (`anomalyco/rune`) для Linux, Windows, macOS и Android.

## Зачем это нужно?
Вместо прошивки роутера под VPN достаточно указать IP-адрес вашего ПК, Mac или телефона в поле **«Шлюз» (Gateway)** на телевизоре (LG webOS / Samsung Tizen). По умолчанию ОС блокирует пересылку пакетов (IP forwarding + NAT) между локальной сетью и VPN-туннелем — **G8Way** включает её одной кнопкой и чисто откатывает при выключении.

## Как работает под капотом
- **Linux**: включает `net.ipv4.ip_forward=1`, поднимает изолированную таблицу `nftables` (`inet g8way`, с откатом на `iptables`) с `MASQUERADE` на VPN-интерфейс и **TCP MSS clamping** (чтобы YouTube/TLS не зависали из-за MTU туннеля). Права запрашиваются через `pkexec` / `sudo`.
- **Windows**: включает `Set-NetIPInterface -Forwarding Enabled` и создаёт `New-NetNat -Name G8WayNAT` через UAC (`RunAs`).
- **macOS**: включает `net.inet.ip.forwarding=1` и загружает изолированный `pfctl` anchor `com.g8way` через `osascript`.
- **Android**: включает `ip_forward`, `iptables MASQUERADE` и policy routing `ip rule` в таблицу `tun0`.
  > **Важно про Android:** полноценный L3-шлюз (чтобы ТВ указывал телефон именно как «Шлюз») технически требует **Root (Magisk / KernelSU)**, так как Android без root не разрешает менять `ip_forward`, `iptables` и таблицы маршрутизации.

## Локальная сборка

### Linux (включая Arch Linux)
```bash
sudo pacman -S libxkbcommon wayland
cargo build --release --bin g8way
./target/release/g8way
```

### Windows (MSVC)
```powershell
cargo build --release --bin g8way
```

### macOS
```bash
cargo build --release --bin g8way
```

### Android APK (через `rune-cli`)
```bash
./scripts/build-android.sh
```

## Автоматическая сборка всех 4 платформ (без Mac и Windows)
В проект уже добавлен `.github/workflows/release.yml`. Залейте репозиторий на GitHub и запустите workflow **Build G8Way** (вручную через *Actions → Run workflow* или по тегу `v0.1.0`) — GitHub Actions автоматически соберёт готовые бинарники для **Linux, Windows, macOS и Android APK**.
