<p align="center">
  <img src="data/icons/voxora.svg" width="96" height="96" alt="Logo Voxora" />
</p>

<h1 align="center">Voxora</h1>

<p align="center"><strong>Your voice. Everywhere.</strong><br/>Dettatura vocale open source e offline per Linux.</p>

Voxora permette di dettare direttamente nel campo di testo attivo tramite una scorciatoia globale e un piccolo pannello flottante con microfono. Il riconoscimento vocale avviene localmente: niente account cloud e nessun invio dell'audio. Il codice sorgente è disponibile con licenza MIT.

Per la documentazione in inglese consulta [README.md](README.md).

## Download e installazione

Apri [GitHub Releases](https://github.com/MattimaxForce/voxora/releases/latest) e scarica il pacchetto adatto alla tua distribuzione e architettura.

| File | Sistemi | Installazione |
|---|---|---|
| `.deb` | Ubuntu, Debian, Linux Mint e derivate (amd64, arm64) | Doppio clic oppure `sudo apt install ./voxora*.deb` |
| `.rpm` | Fedora, openSUSE e derivate (amd64, arm64) | Gestore software oppure `sudo dnf install ./voxora*.rpm` |
| `.AppImage` | Linux x86_64 | Rendi eseguibile e avvia; leggi la nota sulle dipendenze |
| `.tar.gz` | Installazione manuale (amd64, arm64) | Estrai e avvia `./install.sh` |

Usa **amd64** per la maggior parte dei PC Intel/AMD a 64 bit e **arm64** per dispositivi ARM a 64 bit. Attualmente l'AppImage viene generata soltanto per x86_64.

### Primo avvio

1. Apri **Voxora** dal menu delle applicazioni.
2. Entra nella sezione **Modelli** delle impostazioni.
3. Seleziona lingua e modello, poi premi esplicitamente **Scarica**.
4. Dopo il download, il riconoscimento funziona offline.
5. Usa la scorciatoia predefinita **Super + Alt + H** per mostrare o nascondere il pannello.

**Durante l'installazione e il primo avvio non viene scaricato alcun modello vocale.** I modelli e la libreria Vosk vengono scaricati soltanto dopo la selezione e la conferma esplicita dell'utente.

### Avvio automatico opzionale

L'avvio automatico è disabilitato per impostazione predefinita. Abilita **Avvia in background all'accesso** in Impostazioni → Generale soltanto se vuoi avviare Voxora insieme alla sessione desktop. Puoi disabilitarlo in qualsiasi momento.

## Funzionalità

- Riconoscimento vocale offline con Vosk.
- Motore Rust leggero e interfaccia GTK4/libadwaita.
- Pannello flottante compatto con microfono animato.
- Scorciatoia globale personalizzabile.
- Inserimento diretto del testo con `ydotool` su Wayland e `xdotool` su X11.
- Modelli vocali opzionali, scaricati su richiesta.
- Impostazioni per microfono, tema, lingua e avvio automatico.

## Compatibilità e dipendenze

Voxora è pensato per desktop Linux con GTK4, libadwaita e ALSA/PipeWire. L'inserimento automatico del testo dipende dal server grafico:

- **Wayland:** richiede `ydotool` e accesso a `/dev/uinput`. Alcune distribuzioni richiedono una configurazione dei permessi da amministratore e un nuovo accesso alla sessione.
- **X11:** utilizza `xdotool`.

**Nota AppImage:** l'AppImage attuale include i file propri di Voxora, ma usa GTK4, libadwaita, PyGObject e componenti audio/input forniti dal sistema. Su Ubuntu e Debian, per l'installazione più semplice è consigliato il pacchetto `.deb`.

## Compilazione dai sorgenti

Su Ubuntu/Debian installa le dipendenze:

```bash
sudo apt update
sudo apt install build-essential pkg-config libasound2-dev \
  python3 python3-gi gir1.2-gtk-4.0 gir1.2-adw-1 cargo rustc
```

Compila e avvia il motore:

```bash
cargo build --locked --release
./target/release/voxora-engine settings
```

Esegui i controlli:

```bash
cargo fmt --all -- --check
cargo test --locked
python3 -m unittest discover -s tests -v
python3 -m py_compile ui/*.py
bash -n packaging/*.sh
```

## Release automatiche

La pubblicazione di un tag, ad esempio `v0.1.0`, avvia GitHub Actions. Il workflow genera pacchetti Debian e RPM per amd64 e arm64, archivi portabili per entrambe le architetture e un'AppImage x86_64. I file vengono allegati automaticamente alla GitHub Release. Nessun pacchetto include modelli vocali.

Prima del primo push, sostituisci `OWNER` in `Cargo.toml` e nei link di questo README con il tuo nome utente o la tua organizzazione GitHub.

Dettagli: [packaging/README-DISTRIBUTION.md](packaging/README-DISTRIBUTION.md).

## Contribuire

Segnalazioni, richieste e pull request sono benvenute. Leggi [CONTRIBUTING.md](CONTRIBUTING.md).

## Privacy

Il riconoscimento avviene localmente. Voxora non invia l'audio del microfono a servizi cloud e non richiede un account. I download di modelli e runtime avvengono soltanto su richiesta esplicita.

## Licenza

MIT. Consulta [LICENSE](LICENSE).
