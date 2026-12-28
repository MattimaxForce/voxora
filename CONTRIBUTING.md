# Contribuire a Voxora

Grazie per l'interesse. Voxora è un progetto Linux desktop: le modifiche devono mantenere l'applicazione leggera, locale e accessibile anche a chi non conosce il terminale.

## Prima di inviare una modifica

- Non aggiungere modelli vocali, binari compilati, cartelle `target/` o cache al repository.
- Non introdurre servizi cloud, telemetria o invio di audio in rete.
- La digitazione deve avvenire nell'applicazione che aveva il focus; non sostituirla con una copia silenziosa negli appunti.
- Verifica sia GNOME Wayland sia X11 quando possibile.
- Mantieni i testi dell'interfaccia sincronizzati in italiano e inglese.

## Test locali

```bash
cargo test --locked
python3 -m unittest discover -s tests -v
python3 -m py_compile ui/*.py
bash -n packaging/install.sh packaging/uninstall.sh packaging/build-appimage.sh
```

Apri una issue con versione Ubuntu/GNOME, tipo sessione (Wayland/X11), versione Voxora e output di `voxora-engine doctor`. Non allegare registrazioni vocali contenenti dati personali.
