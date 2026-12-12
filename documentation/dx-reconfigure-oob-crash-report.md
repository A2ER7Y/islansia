# Bug report — kwin-effects-better-blur-dx : SEGV in BlurEffect::reconfigure on out-of-range BlurStrength

**Title suggestion:** `SEGV in BlurEffect::reconfigure when BlurStrength is out of range (kcfg has no min/max; blurStrengthValues has 15 entries)`

## Environment
- OS: Fedora 44 x86_64 (KDE Plasma)
- KWin: kwin_wayland 6.8.3-2.fc44 (Wayland session)
- Effect: kwin-effects-better-blur-dx 2.6.0 (git 811bce8), COPR `infinality/kwin-effects-better-blur-dx`, build `2.6.0-1.20261124_073750git811bce8.fc44`
- GPU: NVIDIA GeForce RTX 5070 (Vulkan)

## Steps to reproduce
1. Install and enable the effect (kwinrc `[Plugins] better_blur_dxEnabled=true`), it loads fine with default config.
2. Write an out-of-range value into the effect's config group (the KCM slider would never allow this, but the kcfg entry declares a bare `Int` with no min/max):
   `kwriteconfig6 --file kwinrc --group Effect-better-blur-dx --key BlurStrength --type int 100`
   (values 0, 25, 50, 75 also reproduce)
3. Trigger a reconfigure, e.g. via DBus:
   `gdbus call --session --dest org.kde.KWin --object-path /Effects --method org.kde.kwin.Effects.reconfigureEffect better_blur_dx`
4. **kwin_wayland segfaults immediately**; systemd restarts it, all Wayland clients die with it.
   Note: the crash also happens at effect *load* if the config already holds an out-of-range
   value, because the constructor calls `reconfigure(ReconfigureAll)` (blur.cpp:223) — so a stale
   kwinrc value makes the effect unloadable, not just unstable at runtime.

## Root cause (source analysis, commit 811bce8)
`src/blur.cpp`, `BlurEffect::reconfigure()`:

```cpp
int blurStrength = BlurConfig::blurStrength() - 1;
m_iterationCount = blurStrengthValues[blurStrength].iteration;   // line ~366
```

`blurStrengthValues` is built by `initBlurStrengthValues()` with `numOfBlurSteps = 15`
(blur.cpp:303) → only indices **0..14** are valid. `src/blur.kcfg` declares
`<entry name="BlurStrength" type="Int">` with `<default>15</default>` but **no `<min>`/`<max>`**,
so any integer written into kwinrc is accepted. With BlurStrength=100 the index is 99 →
out-of-bounds read → UB → SEGV (crash offset `better_blur_dx.so + 0x9eca`).

## Backtrace (main thread, from systemd coredump)
```
KCrash::defaultCrashHandler(int)
__restore_rt
BBDX::BlurEffect::reconfigure(QFlags<KWin::Effect::ReconfigureFlag>)  (better_blur_dx.so + 0x9eca)
EffectsAdaptor::qt_metacall(QMetaObject::Call, int, void**)
QDBusConnectionPrivate::deliverCall(...)
...
QCoreApplication::exec()
main
```
Full coredump: `/var/lib/systemd/coredump/core.kwin_wayland.1000.<boot>.93350.<ts>.zst` (on the reporter's machine, kwin/6.8.3-2.fc44).

## Suggested fix
Clamp before indexing, and enforce the range in the kcfg:

```cpp
int blurStrength = std::clamp(BlurConfig::blurStrength() - 1, 0, int(blurStrengthValues.size() - 1));
```

and in `blur.kcfg`:
```xml
<entry name="BlurStrength" type="Int">
    <min>1</min>
    <max>15</max>
    <default>15</default>
</entry>
```

## Verified workaround
Keeping BlurStrength within **1..15** makes runtime reconfigure work perfectly: tested 1/8/15
via DBus reconfigureEffect — no crash, and the blur visibly scales (island interior std-dev on a
fine-noise backdrop: 2.2 → 0.0 → 0.0). So the runtime config channel is fine; only the missing
range validation is the bug.
