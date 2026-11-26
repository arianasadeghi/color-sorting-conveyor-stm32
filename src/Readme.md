# Proiect Banda Transportoare - Sistem Automat de Sortare Cromatica

 Acest sistem reprezinta o solutie completa pentru sortarea automata a obiectelor colorate pe o banda transportoare. Proiectul integreaza senzori de lumina, actuatoare de precizie si un ecran grafic pentru monitorizare, totul fiind gestionat printr-o arhitectura asincrona bazata pe framework-ul Embassy.

## 1. Descrierea Proiectului
Obiectivul principal al proiectului a fost crearea unui sistem mecatronic capabil sa identifice culoarea obiectelor in timp real si sa le redirectioneze automat. Sistemul utilizeaza un microcontroler STM32 Nucleo, programat in Rust, profitand de siguranta memoriei si de eficienta executiei asincrone pentru a gestiona simultan senzorii, motoarele si interfata grafica.

## 2. Componente Hardware
- **Unitate de procesare:** STM32 Nucleo.
- **Senzor de culoare:** TCS34725 (I2C) - utilizat pentru determinarea compozitiei cromatice (R, G, B) a obiectelor.
- **Sistem de transport:** Motor pas cu pas (4 faze) cu driver dedicat pentru controlul vitezei benzii.
- **Sistem de sortare:** Motor Servo (PWM) actionat pentru a devia obiectele respinse.
- **Interfata:** Ecran TFT (SPI) pentru afisarea modului curent de sortare si a alertelor.
- **Interfata utilizator:** Buton (PC13) pentru navigarea intre modurile de sortare.

## 3. Arhitectura Software
Proiectul utilizeaza framework-ul **Embassy** pentru a implementa un model de executie asincron, esential pentru sistemele embedded care trebuie sa reactioneze in timp real.

### Principalele module:
- **Task-ul principal:** Gestioneaza bucla de sortare si citirea senzorului.
- **Driver SPI:** Gestioneaza comunicatia cu ecranul TFT pentru actualizarea rapida a pixelilor.
- **Control PWM:** Genereaza semnale pentru pozitionarea precisa a bratului servo.
- **Logica de Sortare:** Algoritmul utilizeaza o metoda de dominanta cromatica cu corectie de bias (penalizare) pentru a compensa reflexiile interne si spectrul LED-ului senzorului.

## 4. Mod de Operare si Logica
Sistemul parcurge urmatoarele etape:
1. **Calibrare:** La pornire, senzorul efectueaza o medie a luminii ambientale (Clear channel) pentru a stabili o referinta de "fundal".
2. **Monitorizare:** Banda ruleaza continuu. Senzorul esantioneaza valorile R, G, B.
3. **Decizie:** Daca valoarea "Clear" difera de referinta (obiect detectat), se calculeaza intensitatea culorilor. Se aplica o logica de prioritate:
   - Se elimina zgomotul (reflexiile albastre ale LED-ului alb).
   - Se aplica praguri de dominanta pentru a diferentia corect intre Rosu, Verde, Albastru, Galben, Alb si Roz.
4. **Actiune:** - Daca obiectul corespunde culorii setate pentru respingere, banda asteapta ca piesa sa ajunga in dreptul bratului, activeaza servo-ul, apoi reseteaza pozitia.
   - Daca obiectul este acceptat, sistemul doar notifica utilizatorul, banda continuand sa ruleze.

## 5. Instructiuni de Utilizare
1. **Pornire:** Conectati placa la sursa de energie.
2. **Calibrare:** Sistemul va afisa mesajul de calibrare; asigurati-va ca banda este libera.
3. **Selectie:** Folositi butonul PC13 pentru a comuta modul de sortare. Ecranul va afisa numele culorii pe care banda o va respinge.
4. **Sortare:** Plasati obiectele pe banda. Sistemul va actiona automat in functie de culoare.

## 6. Documentatie Tehnica
Proiectul foloseste `defmt` pentru log-uri in timp real si `panic-probe` pentru gestionarea erorilor, facilitand un proces de debugging eficient direct din mediul de dezvoltare.

