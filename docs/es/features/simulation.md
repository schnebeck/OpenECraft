# Simulación de circuitos

Poner en marcha los circuitos de un proyecto: accionar pulsadores e interruptores, ver reaccionar relés, lámparas, motores, PLC y cilindros, y leer tensiones y corrientes.

## Qué se simula

La simulación toma el circuito del esquema tal como está dibujado: las conexiones,
las funciones de los aparatos y los datos de sus artículos. No hay nada que preparar.

- **Fuentes**: los potenciales con una tensión (`+24V`, `L1` a `L3`, `N`), las
  fuentes de alimentación y los transformadores alimentan sus circuitos. Se calculan
  circuitos de corriente continua, monofásicos y trifásicos; cada potencial tiene su
  tensión y cada aparato su corriente y su potencia.
- **Aparatos de maniobra**: pulsadores, interruptores, paradas de emergencia,
  sensores y aparatos de protección se accionan a mano; relés y contactores se
  excitan y caen tras sus tiempos, y los contactos temporizados a la conexión y a la
  desconexión siguen tras el tiempo del artículo.
- **Cargas**: las lámparas se encienden, los motores giran y muestran si giran en
  marcha directa o inversa, las bobinas de válvula conmutan. Un motor toma su
  corriente de arranque hasta que alcanza su velocidad. Los diodos y los LED solo
  conducen en un sentido.
- **Instrumentos de medida y funciones genéricas**: la corriente atraviesa un
  instrumento de medida o una función genérica por los pares de puntos de conexión que
  declara su definición de función (un contador de energía directo: 1:2 3:4 5:6 N:N');
  así se alimentan también los aparatos que hay detrás.
- **Cables**: un conductor de un cable con longitud y sección pierde tensión: lo que
  alimenta recibe menos que lo que lo alimenta
  ([cables, motores y contactos](#cables-motores-y-contactos)).
- **PLC**: las entradas y las salidas del PLC forman parte del circuito, y un
  programa en texto estructurado se ejecuta entre ellas ([el PLC y su programa](#el-plc-y-su-programa)).
- **Movimientos**: los cilindros del esquema de fluidos y los movimientos del
  proyecto se mueven y accionan sus interruptores de posición ([movimientos](#movimientos-cilindros-y-partes-de-la-planta)).
- **Técnica de fluidos**: el aire comprimido y el aceite van de las fuentes a los
  cilindros por las válvulas, y cada manguera tiene su presión y su caudal
  ([presiones y caudales](#presiones-y-caudales)).

Los valores para los que el proyecto no tiene datos, como la potencia de una lámpara
sin artículo, se suponen y se listan en el informe *Simulación: valores supuestos*.

## El espacio de trabajo Simulación

*Herramientas › Simulación* abre el espacio de trabajo, **F5** inicia y termina la
simulación. Mientras funciona, la página muestra el circuito en colores:

| Color | Significado |
| --- | --- |
| Rojo | Con tensión: una fuente llega al cable; una manguera con presión |
| Azul | Conductor de retorno; una manguera sin presión |
| Gris | Sin tensión: ninguna fuente llega al cable |
| Naranja | En funcionamiento: una lámpara encendida, un motor que gira, una bobina activada |
| Verde | Accionado: un contacto con el camino que cierra, una válvula que ha conmutado, un cilindro que ha dejado su inicio |
| Magenta | Un aparato con un defecto, o en el camino de un cortocircuito |

- Un clic en un pulsador lo pulsa un momento, **Mayús+clic** lo mantiene pulsado. Un
  clic en un interruptor, un aparato de protección o un sensor lo conmuta.
- *Pausa* detiene el tiempo, *Paso a paso* deja pasar 10 ms y *Restablecer* empieza
  desde el reposo. *Velocidad de la simulación* ralentiza el tiempo hasta 1/100, para
  ver cómo se excita un relé.
- El panel *Control de la simulación* lista los aparatos con su estado, tensión y
  corriente, los movimientos y los escenarios del proyecto.
- Las páginas no se pueden editar mientras la simulación funciona: terminarla con
  F5, cambiar el circuito e iniciarla de nuevo. Un proyecto cambiado por un comando
  empieza otra vez desde el reposo.

## Tensiones, corrientes y el cronograma

El puntero sobre un cable o un símbolo lee allí la tensión, la corriente y la
potencia, como un instrumento de medida. Unas perlas recorren los cables en el
sentido de la corriente.

Un conductor de un cable muestra además la tensión que pierde, en voltios y en
porcentaje de la que lo alimenta, y un motor su velocidad en porcentaje. Una manguera
da su presión y su caudal, una válvula o un accesorio lo que pasa por él, y un
cilindro la presión sobre su pistón y la velocidad del pistón.

El panel *Cronograma* dibuja los estados de los aparatos, las entradas y las salidas
del PLC y el recorrido de los movimientos a lo largo del tiempo. **Alt+clic** en un
cable o un símbolo añade su tensión o su corriente como punto de medida, en una
manguera su presión; un segundo Alt+clic lo quita.

*Exportación* guarda la página o todas las páginas en el estado simulado (SVG, PDF),
el cronograma (SVG) y los valores registrados (CSV).

## Escenarios

Un escenario es una lista de pasos que accionan aparatos, dejan pasar el tiempo y
dicen lo que se espera. Un proyecto conserva sus escenarios; se escriben y se
reproducen en el panel *Control de la simulación*, y la comprobación del proyecto
reproduce cada uno e informa de lo que no esperaba. Un circuito cambiado más tarde
se prueba así de nuevo con cada comprobación.

```text
press -S3; wait 0.2; release -S3
wait 0.3
expect -K1 on; expect -M1 forward; expect -P1 works
expect -K1 current > 0.05
```

| Paso | Qué hace |
| --- | --- |
| `press -S1`, `release -S1` | Pulsa y suelta un pulsador |
| `set -S1 on`, `set -S1 off` | Pone un interruptor, un aparato de protección o un sensor |
| `wait 0.5`, `wait 200ms` | Deja pasar el tiempo |
| `expect -K1 on`, `off`, `works`, `idle` | El estado de un aparato, o si una carga funciona |
| `expect -M1 forward`, `reverse` | El sentido de giro de un motor |
| `expect -P1 voltage > 20`, `current < 1`, `power > 2` | Una tensión (V), una corriente (A) o una potencia (W) |
| `set Reset on`, `set Level 40`, `free Reset` | Fija una variable del PLC a mano y la libera de nuevo |
| `expect Fault on`, `expect Count = 3` | Una variable del PLC |
| `fault -M1 short`, `open`, `earth`, `blocked`, `repair -M1` | Pone un defecto en un aparato y lo quita |
| `set -MM1 100`, `expect -MM1 on`, `expect Part > 50` | Pone un movimiento (porcentaje de su recorrido) y espera dónde está |

Los pasos se separan con `;` o saltos de línea; una línea que empieza por `#` es un
comentario.

## El PLC y su programa

Las entradas del PLC leen las tensiones del circuito y sus salidas lo alimentan. El
panel *Programa de PLC* contiene un programa en **texto estructurado** (IEC 61131-3)
y su tiempo de ciclo; el programa nombra las entradas y las salidas por su nombre
simbólico o su dirección.

```text
VAR
    Eject : TP;
    Stuck : TON;
END_VAR
Eject(IN := Part_present AND Motor_running, PT := T#300ms);
Valve := Eject.Q;
Stuck(IN := Part_present, PT := T#2s);
IF Stuck.Q THEN
    Fault := TRUE;
ELSIF Reset THEN
    Fault := FALSE;
END_IF;
```

- El lenguaje tiene asignaciones, `IF`, `CASE`, `FOR`, `WHILE` y `REPEAT`, los
  temporizadores `TON`, `TOF` y `TP`, los contadores `CTU` y `CTD`, los flancos
  `R_TRIG` y `F_TRIG` y los biestables `SR` y `RS`.
- Mientras la simulación funciona, el panel lista las entradas, las salidas y las
  variables con sus valores. Un valor se fija allí a mano, y un clic en una entrada o
  una salida de la página también lo fija; el siguiente clic lo libera.
- Sin programa, las salidas son lo que se fija a mano.
- La comprobación del proyecto informa de un programa que no se puede leer, con su
  línea.

## Un PLC externo

En lugar del programa del proyecto, la simulación puede funcionar con un PLC fuera de
ella: TwinCAT 3 en este ordenador o en otro, PLCSIM Advanced, un PLC de software. Un
plugin lo conecta mediante una **pasarela de PLC** ([Pasarelas de
PLC](../plugins.md#pasarelas-de-plc)); el plugin de ejemplo
`examples/plugins/plc_gateway_twincat` conecta TwinCAT 3 por ADS.

- *Control de la simulación › PLC* elige el PLC: *Programa integrado* o una pasarela de
  un plugin, con su configuración (como el AMS Net ID). La elección queda en el
  ordenador, no en el proyecto.
- *Al paso* ejecuta un ciclo del PLC por ciclo de la simulación, de modo que un
  escenario da el mismo resultado que con el programa integrado. *Con su propio reloj*
  deja que el PLC funcione por su cuenta: la simulación sigue el reloj del ordenador en
  tiempo real, y *Velocidad de la simulación* se queda en tiempo real.
- Antes de que una pasarela inicie su programa por primera vez, el editor pregunta, y
  vuelve a preguntar cuando el programa cambia.
- El editor espera al PLC junto a su ventana, que sigue respondiendo mientras el PLC se
  conecta, responde despacio o no responde. Una línea bajo el PLC dice lo que hace: los
  ciclos y el tiempo de cada uno, cuánto tiempo lleva esperando, los nombres que no
  conoce, el error que lo detuvo. El panel *Programa de PLC* indica que su programa no
  es el que está en marcha.
- *Reproducir* reproduce un escenario con el PLC junto a la ventana, con su progreso y
  *Cancelar*.
- En la línea de comandos, `simulate` admite `plc`, `plc_args` y `all_scenarios` y
  reproduce cada escenario del proyecto con el PLC; `list_plc_backends` lista los PLC y
  su configuración. El servidor MCP solo inicia una pasarela con `mcp --allow-plc
  <names>`. La comprobación del proyecto reproduce los escenarios con el programa
  integrado, para dar el mismo resultado en cada ordenador.

## Aparatos de protección y defectos

Un interruptor automático, un fusible o un guardamotor con un artículo dispara como
dice su característica: soporta una sobrecarga durante un tiempo y abre un
cortocircuito de inmediato. La corriente de cortocircuito del punto de alimentación
([cálculos eléctricos](calculations.md#cálculos-eléctricos-y-verificación))
limita lo que entrega la red.

Un defecto se pone en un aparato con el botón derecho del ratón en el panel *Control
de la simulación*, o con el paso de un escenario: un **cortocircuito**, una
**interrupción** o un **defecto a tierra**; un motor puede además estar
**bloqueado**. La página muestra el aparato en magenta, y el editor indica qué
aparato de protección disparó con qué corriente.

Un camino sin resistencia entre dos potenciales de distinta tensión, o entre los
bornes de una fuente de alimentación o de un transformador, es un cortocircuito: un
pulsador entre dos fases, un contacto que une +24V y 0V, un aparato con un defecto.
El editor lo indica con los potenciales que une y los aparatos que lo forman, y la
página muestra esos aparatos en magenta mientras dura. Un aparato de protección en el
camino dispara; sin él el cortocircuito dura hasta que el camino se abre.

## Cables, motores y contactos

- **Caída de tensión**: un conductor de un cable con longitud y sección tiene su
  resistencia a la temperatura de servicio. Lo que alimenta recibe menos tensión, y
  un relé detrás de un cable demasiado largo no se excita. El informe *Simulación:
  caída de tensión de los cables* lista la corriente y la pérdida de cada conductor.
  Los cables dentro del armario no tienen resistencia.
- **Arranque de motores**: un motor toma su corriente de arranque y alcanza su
  velocidad en su tiempo de arranque, más tarde con menos tensión. Las propiedades
  *Relación de corriente de arranque* y *Tiempo de arranque* del motor los fijan, o
  la línea `Locked rotor current` de los datos técnicos de su artículo (`6 x In` o
  una corriente); sin datos, la simulación supone 5 veces la corriente asignada y
  0,5 s. Un motor bloqueado mantiene su corriente de arranque hasta que dispara su
  aparato de protección.
- **Rebote de contactos**: con *Los contactos rebotan al cerrarse* en el panel
  *Control de la simulación*, un contacto que se cierra se abre y se cierra dos veces
  más antes de quedar cerrado. La propiedad *Tiempo de rebote* del aparato fija el
  tiempo en ms; sin ella, relés y contactores rebotan 3 ms, pulsadores e
  interruptores 5 ms.

## Movimientos: cilindros y partes de la planta

Un movimiento es lo que el circuito mueve. Tarda su tiempo y acciona interruptores
de posición en una parte de su recorrido.

- Los **cilindros** del [esquema de fluidos](fluid-and-process.md#técnica-de-fluidos)
  se mueven solos: un cilindro al que llega una fuente se mueve por las presiones
  sobre su pistón, tan rápido como lo permiten sus válvulas y mangueras
  ([presiones y caudales](#presiones-y-caudales)). Un cilindro sin fuente sale en un
  segundo mientras la bobina de su válvula está activada y vuelve por su muelle o
  por la segunda bobina. Los interruptores de posición vinculados al cilindro se
  accionan en los extremos de su recorrido.
- Los **movimientos del proyecto** describen el resto de la planta: un carro, una
  pieza en una cinta, un nivel. *Control de la simulación › Movimientos › Nuevo
  movimiento* toma los aparatos que lo mueven hacia delante y hacia atrás (un motor
  en marcha inversa lo mueve hacia atrás), el tiempo del recorrido y los
  interruptores de posición con la parte del recorrido en la que están accionados,
  en porcentaje: `-BG1 95-100, -BG2 0-5`.
- El panel muestra dónde está un movimiento, y su control deslizante lo pone ahí a
  mano. El cronograma dibuja su recorrido, y el puntero sobre un cilindro lee su
  posición.

## Presiones y caudales

Los esquemas de fluidos se calculan con el circuito: cada manguera es una línea con
una presión, y lo que une dos líneas deja pasar un caudal que crece con la presión
que pierde.

- **Fuentes**: un suministro de aire comprimido, una bomba o un compresor alimenta su
  línea con la *Presión de servicio* del aparato, o si no con la presión del proyecto
  (sin datos, 6 bar para aire comprimido y 160 bar para aceite). Una bomba o un
  compresor entrega mientras funciona el aparato vinculado a él. Los depósitos y los
  silenciadores están a 0 bar, igual que una conexión de escape de una válvula a la
  que no hay nada conectado.
- **Válvulas**: las válvulas distribuidoras 3/2, 4/2 y 5/2 siguen a sus bobinas: una
  válvula con una bobina vuelve por su muelle, una con dos bobinas se queda donde la
  última la ha puesto. Una válvula de retención deja pasar en un sentido, una
  válvula reguladora de caudal unidireccional estrangula un sentido, y un regulador
  de presión o una unidad de mantenimiento con una *Presión de servicio* la mantiene
  detrás de sí.
- **Caudal**: la propiedad *Caudal* de una válvula o de un accesorio es lo que pasa
  por él con una pérdida de presión de 1 bar (el aire comprimido en litros normales
  por minuto); las mangueras cuentan por su longitud y su *Diámetro nominal*.
- **Cilindros**: *Diámetro del pistón*, *Diámetro del vástago* y *Carrera* dan las
  fuerzas y el volumen que hay que llenar (sin datos 32 mm y 100 mm, 50 mm y 200 mm
  con aceite). Un cilindro se mueve cuando las presiones vencen su rozamiento, y uno
  de simple efecto vuelve por su muelle. Una válvula reguladora de caudal en su
  línea lo frena.
- El puntero lee la presión y el caudal de una manguera y la velocidad de un pistón,
  el informe *Simulación: presiones y caudales* los lista en reposo y después de cada
  escenario, y el informe *Simulación: valores supuestos* lo que no tenía datos.
- Un movimiento del proyecto con el nombre de un cilindro ocupa el lugar del que la
  simulación deduce.

## Informes, comprobaciones y la línea de comandos

- Informes: *Simulación: tensiones y corrientes* (el circuito en reposo y después de
  cada escenario), *Simulación: caída de tensión de los cables*, *Simulación:
  presiones y caudales*, *Simulación: escenarios* y *Simulación: valores supuestos*.
- Comprobaciones: *Escenarios de simulación*, *Programa de PLC de la simulación* y
  *Movimientos de la simulación* forman parte de la [comprobación del proyecto](reports-and-checks.md#comprobación-del-proyecto).
- La [línea de comandos y el servidor MCP](../command-line.md) simulan sin ventana:
  `simulate` reproduce pasos o un escenario y responde con el estado del circuito,
  `simulation_step` avanza paso a paso. `set_simulation_scenario`, `set_plc_program`,
  `set_simulation_motion` y `set_simulation_options` escriben lo que el proyecto
  conserva.
- Los [plugins](../plugins.md#plugins-de-rust) añaden modelos de aparatos que dicen a
  la simulación qué es un símbolo en el circuito.

```bash
openecraft-cli -p conveyor.oec simulate --steps "press -S3; wait 0.5; expect -M1 forward"
openecraft-cli -p conveyor.oec simulate --scenario "Part ejected"
openecraft-cli -p conveyor.oec export --format simulation_timing --options "scenario=Part ejected" --path timing.svg
```

## Ejemplos y límites

El ejemplo *4 · Transportador con PLC y armario eléctrico* tiene escenarios, un
programa de PLC y una pieza que avanza por la cinta; *5 · Prensa electroneumática*
mueve sus cilindros con sus válvulas.

La simulación calcula los estados entre los eventos de conmutación con modelos
sencillos: la corriente de arranque de un motor baja por escalones, los contactos
rebotan a intervalos iguales, y un caudal es proporcional a la presión que pierde,
con el aire comprimido tomado como incompresible. Deja fuera la reactancia de los
cables y la resistencia de los cables dentro del armario, así como las válvulas
limitadoras de presión, los acumuladores y los símbolos de P&ID. Apoya la
planificación y no sustituye la prueba de la planta.
