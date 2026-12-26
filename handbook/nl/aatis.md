De USB-modems van de Arbeitskreis Amateurfunk und Telekommunikation in der Schule (AATiS) werken als HID-apparaat, zonder stuurprogramma
en zonder seriële poort. Laag 2 en kanaaltoegang draaien in Paxon.

## Geschikte apparaten {#hardware}

| Apparaat | Modi |
|---|---|
| AATiS AS296 | 1200 baud AFSK, 4800 en 9600 baud FSK |
| AATiS AS607 | als AS296 |

De transceiver PR430 heeft een [eigen soort apparaat](page:pr430).

## Vereisten {#needs}

- modem met USB-kabel,
- aansluiting op de transceiver; voor 4800 en 9600 baud een data-aansluiting met rechtstreekse toegang tot discriminator en modulator.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `AATiS`.
2. **Modem** blijft bij één modem leeg, anders kies je het uit de lijst.
3. Kies de **Modus**.
4. Klik op **OK** en dan op **Toepassen**.

| Modus | Gebruik |
|---|---|
| `1200` | AFSK, gebruikelijk op 2 m |
| `9600`, `4800` | FSK, gebruikelijk op 70 cm |
| `9600/1200`, `1200/9600` | satellietverkeer met verschillende datasnelheden voor uplink en downlink |

De status noemt modem, modus en firmwareversie.

## Recht onder Linux {#linux}

De toegang tot het HID-apparaat vereist een udev-regel. De pakketten voor Debian, Fedora en Arch installeren die; bij de `tar.gz` moet je
hem met de hand kopiëren en daarna het modem opnieuw insteken:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Problemen oplossen {#trouble}

Het modem wordt niet gevonden
:   Steek het opnieuw in. Controleer onder Linux het [recht](page:aatis#linux). Een ander programma mag het modem niet geopend hebben.

Het tegenstation antwoordt niet
:   Controleer PTT-lijn, zwaai en TXDELAY; standaard is 25, dus 250 ms.

Geen ontvangst
:   Open de squelch en controleer de **Modus**.
