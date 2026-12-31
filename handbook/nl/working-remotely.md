Nadat je een radiocomputer hebt toegevoegd, werkt het venster met de core daar. Bediening en dialoogvensters zijn gelijk aan het lokale
gebruik; verschillen zijn er bij bestanden, meerdere vensters en een onderbroken verbinding.

## Van computer wisselen {#switch}

De naam rechts in de menubalk opent de lijst met computers. Met het toetsenbord open je die met `Ctrl` en de toets links van de `1`.

![De lijst met computers in de menubalk](scene:computers)

- De eerste regel is je eigen computer, te herkennen aan de toevoeging «(lokaal)».
- Een beeldscherm naast de naam staat voor je eigen computer, een wereldbol voor een andere.
- De stip bij het pictogram is groen als er verbinding is, anders rood.
- De tooltip noemt versie, werkwijze, looptijd, aantal vensters, adres en aanmelding bij de relay.

Bij het wisselen blijven de radioverbindingen van beide computers bestaan, als de core daar
[zonder venster doordraait](page:without-window). Bij de volgende start maakt Paxon verbinding met de laatst gekozen computer.
Het venster houdt de lijsten in het dialoogvenster **Verbinden** voor elke computer apart bij.

## Bestanden verzenden {#send}

[Bestanden verzenden](page:send-files) kiest bestanden op de laptop. Paxon brengt ze eerst naar de radiocomputer over; de statusbalk toont
de voortgang. Daarna begint de overdracht via de radio. Een onderbroken verbinding met de laptop heeft daar vanaf dat moment geen invloed
meer op. Verbreekt het tegenstation de verbinding tijdens het uploaden, dan verzendt Paxon het bestand niet en meldt dat.

## Bestanden ophalen {#fetch}

Ontvangen bestanden staan op de radiocomputer. «Bestanden op …» in het menu **Bestand** toont de mappen daarvan, te beginnen met de
ontvangstmap:

1. Kies het bestand; met **Bovenliggende map** kom je bij de overige mappen en stations.
2. Klik op **Downloaden** en kies waar het bestand op de laptop komt.

![De ontvangstmap van de radiocomputer](scene:computer-files)

Sleutelbestanden kun je niet downloaden. Dezelfde weergave verschijnt als je in de instellingen een map kiest, omdat die op de
radiocomputer staat.

## Meerdere vensters {#windows}

Meerdere vensters kunnen tegelijk met één core werken, bijvoorbeeld een op de radiocomputer en een op de laptop. Alle tonen dezelfde
verbindingen, uitvoervensters en instellingen; verzonden tekst verschijnt overal. Het invoervak hoort bij het betreffende venster.

Wijzigen twee vensters de instellingen tegelijk, dan geldt de eerste wijziging. Het andere venster meldt van welke computer die komt en
neemt de nieuwe stand over; herhaal je eigen wijziging dan.

Op dezelfde computer opent het programma opnieuw starten alleen een tweede venster als onder **Werken zonder venster** de optie **Paxon
opnieuw starten opent nog een venster met dezelfde verbindingen** aanstaat.

## Onderbroken verbinding {#interrupted}

Valt de verbinding met de radiocomputer weg, dan verschijnt na drie seconden een mededeling boven de uitvoervensters:

![Mededeling over de onderbroken verbinding met de radiocomputer](scene:link-lost)

- Paxon maakt zelf opnieuw verbinding, ten slotte elke tien seconden. **Nu proberen** doet meteen een poging.
- **Op deze computer werken** wisselt naar de lokale core.
- Radioverbindingen en lopende overdrachten zet de radiocomputer intussen voort. Is de verbinding er weer, dan tonen de uitvoervensters de
  intussen ontvangen tekst.
- Regels die je tijdens de onderbreking invoert, worden niet verzonden, ook niet achteraf. De mededeling noemt het aantal.

Is de radiocomputer bij de programmastart niet bereikbaar, dan herhaalt Paxon de poging zolang de vraag open is. **Op deze computer
werken** start in plaats daarvan de lokale core.

## Beperkingen {#limits}

- Diensten stel je op de radiocomputer zelf in, niet vanaf de laptop. Zie voor de toegang
  [Toegestane computers](page:manage-access#allowed).
- **Bestand › Reservekopie** omvat alleen je eigen computer. Van de radiocomputer maak je daar een reservekopie of met
  [`paxon-core --backup`](page:server#backup).
- Geluiden en meldingen geeft elk venster volgens zijn eigen instellingen.

## Problemen oplossen {#trouble}

De verbinding valt steeds weer weg
:   Controleer wifi en energiebesparing van beide computers. De radiocomputer mag niet in de slaapstand gaan.

«… kent deze computer niet meer»
:   De sleutel is geblokkeerd of vervangen. Sta de computer daar opnieuw toe en voer de nieuwe toegangsregel in met **Nieuwe toegang
    invoeren**.

«Paxon op de andere computer is te oud …»
:   De functie vereist een nieuwere versie op de radiocomputer; zie [Andere kant bijwerken](page:manage-access#update).
