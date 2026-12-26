Paxon usa los canales de radio de una instalación de PC/FlexNet (FlexNet32 de DK7WJ) en Windows. La capa 2 funciona en FlexNet; otras
aplicaciones FlexNet pueden trabajar en paralelo.

Por lo general no merece la pena instalar FlexNet solo para Paxon, porque Paxon maneja [directamente](page:choose-device#have) la mayoría
de los módems y TNC.

## Dispositivos adecuados {#hardware}

Todos los que tengan un controlador para FlexNet32. Tiene sentido con módems que Paxon no admite directamente:

| Dispositivo | Controlador de FlexNet |
|---|---|
| Módem BayCom en el puerto serie, 1200 baudios | `SER12` |
| Módem BayCom en el puerto paralelo, 9600 baudios | `PAR96` |
| Tarjeta USCC y adaptador EPP de BayCom | `USCC`, `EPP` |
| Módem YAM | `YAM` |

Estos controladores acceden directamente al hardware y casi nunca funcionan con adaptadores USB. Si todavía funcionan en un Windows actual
hay que comprobarlo en cada caso.

## Requisitos {#needs}

- Windows; en Linux y macOS, este tipo de dispositivo no está disponible,
- FlexNet32 con al menos un canal configurado. No forma parte de Paxon.

## Configurar {#setup}

1. Comprueba en FlexNet que los canales funcionen.
2. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `PC/FlexNet`.
3. Haz clic en **OK** y después en **Aplicar**.
4. Confirma la petición del Control de cuentas de usuario para `paxon-flexnet.exe`.

El núcleo de FlexNet solo se puede cargar con derechos de administrador. Los recibe únicamente el programa auxiliar, no Paxon.

## Comprobar {#check}

Las **Propiedades** muestran la versión de FlexNet y, en **Canales**, los canales de radio que ofrece también el diálogo **Conectar**.

Si FlexNet mantiene enlaces propios con digipeaters, se encarga él del encaminamiento a destinos lejanos. Elige para ello el canal sin
número.

## Ajustes {#settings}

Salvo el [nombre](page:devices#name), todos los parámetros se ajustan en FlexNet. No hay página **AX.25**, y el
[inspector de enlace](page:ax25#inspector) solo muestra una parte de los valores.

## Solución de problemas {#trouble}

«No se ha encontrado la DLL»
:   Falta `flxapi32.dll` en la carpeta de FlexNet. Vuelve a instalar FlexNet, o pon en la variable de entorno `flexnet` su carpeta y
    reinicia Paxon.

«FlexNet necesita derechos de administrador; la solicitud fue rechazada»
:   Desactiva el dispositivo en **Dispositivos**, haz clic en **Aplicar**, actívalo de nuevo y vuelve a hacer clic en **Aplicar**.

«No se ha encontrado el programa auxiliar de FlexNet»
:   Falta `paxon-flexnet.exe` en la carpeta del programa. Vuelve a instalar Paxon.

«FlexNet solo está disponible en Windows»
:   Usa uno de los [otros tipos de dispositivo](page:choose-device#have).

La lista **Canales** está vacía
:   En FlexNet no hay ningún canal configurado.
