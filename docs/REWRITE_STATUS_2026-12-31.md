# Estado de la reescritura al 31 de diciembre de 2026

La integración continúa en `main`. Esta actualización sustituye las cantidades
de incidencias pendientes del informe del día anterior. El objetivo completo
sigue pendiente.

## Versión jugable

El cliente nativo dispone de menú principal, formulario de entrada y ajustes.
El mundo local permite explorar, combatir, entrenar habilidades, comerciar,
guardar el personaje y recorrer el contenido ya implementado. La versión
continúa en desarrollo y conserva las limitaciones de contenido e
interoperabilidad detalladas al final de este informe.

La comprobación de arranque abrió la ventana con el renderizador de software
y sin caché. Dos sesiones consecutivas con una cuenta desechable validaron
entrada, inventario, movimiento y salida. La segunda sesión recuperó la
posición guardada. Estos recorridos comprueban el inicio de la experiencia.
La verificación visual del mundo completo y el recorrido ordinario de todas
las misiones siguen pendientes.

## Referencia utilizada

El código de contenido y del cliente se contrasta con 2009Scape, revisión
`88f3482b0f86f9d8e22bab6172950c664d512d33`. La caché parcial de verificación
contiene sprites, glifos, métricas y efectos de sonido seleccionados. El
descargador exige respuestas HTTP Range válidas y evita los grupos de música.
Los recursos de referencia permanecen fuera del repositorio.

## Cambios de esta integración

- Las recompensas de Asgarnia, Nature Spirit, Haunted Mine, Tarn, Fremennik
  Trials, Horror from the Deep y Roving Elves incorporan correcciones
  contrastadas con las llamadas originales de recompensa.
- Tourist Trap conserva dos elecciones independientes de XP, incluidas
  elecciones repetidas, a través del guardado y la reconexión.
- Troll Stronghold concede dos lámparas independientes con requisito de
  nivel 30 y rollback si el inventario carece de espacio.
- Los requisitos de las misiones utilizan niveles permanentes derivados de
  XP. Un drenaje temporal no elimina un requisito ya alcanzado.
- El servidor transmite HP y Prayer actuales cuando cambian sin conceder
  XP. El HUD conserva la XP permanente para calcular el nivel base.
- Los orbes utilizan las alturas enteras, colores y posiciones de la
  revisión 530. Sus números cargan `p11_full` cuando está disponible.
- Las secuencias conservan prioridad, repetición, cancelación y retrasos
  expresados en ciclos de cliente.
- Los efectos sintetizados tienen comparación muestra a muestra con Java.
  El audio específico de los 41 hechizos de combate usa identificadores
  explícitos y retrasos separados de lanzamiento e impacto. Los efectos
  posicionales llegan a los oyentes del mismo plano dentro del radio original.
  El impacto toma la posición vigente del objetivo antes de aplicar el daño.
- El chat fijo utiliza las imágenes y estados originales de sus controles.
  La incidencia #62 se cerró después de verificar sus criterios publicados.
- Los impactos mágicos conservan el objetivo elegido al lanzar el hechizo y
  aplican el daño después del retraso correspondiente. La muerte, retirada o
  reaparición del objetivo invalida impactos pendientes de su vida anterior.
- Las pistas usan identificadores y destinos originales dentro de una ruta
  seleccionada por nivel. La migración conserva inventario, banco y carga
  de familiares. Los mapas y puzles tienen una presentación nativa propia.
  La incidencia #102 quedó cerrada tras validar el recorrido actualizado por TCP.
- Los desbloqueos cubren 501 de los 576 archivos con nombre mediante reglas
  de área, misión y entrada a actividades. Quedan 75 sin regla nativa, incluidos
  dos expresamente no disponibles en los metadatos originales.
- El catálogo incorpora 576 archivos con nombre verificados contra el volcado
  de texto y los enums originales. La auditoría solicita exclusivamente
  metadatos y no descarga archivos musicales.
- Kandarin corrige recompensas de Waterfall, Tree Gnome Village, Observatory
  y Sea Slug. WGS comprueba cinco requisitos disponibles y conserva el mínimo
  de 270 QP. Sus dependencias ausentes siguen pendientes. La pieza de dragón
  se selecciona en el servidor. Las probabilidades iguales son una adaptación
  propia, cuya distribución histórica no se ha verificado.
- Plague City concede el pergamino original y guarda por separado el aprendizaje
  de Ardougne Teleport. Edmond repone un pergamino perdido aún sin leer.
- Death Plateau incorpora las etapas originales, la colocación de bolas,
  apuestas, intercambios, comprobación del camino y fabricación de garras.
  Tenzing conserva la venta de botas por 12 monedas tras completar la misión.
  Las partidas antiguas conservan la misión completada. Su progreso parcial
  de la ruta condensada anterior se reinicia al cargar.
- Witch's House incorpora los puzles de seguridad, la patrulla, cuatro formas
  privadas del experimento y la entrega final. El guardado conserva las formas
  derrotadas y la victoria. La retirada del experimento invalida los impactos
  mágicos pendientes dirigidos a su encarnación anterior. La visibilidad
  entre setos y algunas posiciones de acceso usan adaptaciones nativas documentadas.
- Recruitment Drive incorpora los siete exámenes originales y selecciona cinco
  por intento. Incluye Druidic Ritual como requisito, Sir Leye privado, cambio
  de apariencia, reinicio al desconectar y recompensas persistentes.
- Troll Stronghold incorpora rendición de Dad, combate y llaves del general,
  rescates independientes y dos lámparas. Conserva adaptaciones documentadas
  de escaleras, cinemáticas y escape.
- Heroes' Quest incorpora las tres tareas independientes, provisiones obtenidas
  mediante acciones ordinarias, recuperación de objetos tras completarla y
  29.700 XP originales. El golpe exige que un jugador haga ambos papeles de
  las bandas. Este recorrido individual y los pasos de viaje son adaptaciones
  nativas documentadas.
- Druidic Ritual y Heroes' Quest comparten una sola entrada y salida de
  Taverley. La integración elimina las escaleras superpuestas y comprueba
  el viaje de ida y vuelta sin avanzar ninguna misión.
- Zogre concede tres chompies cocinados y dos super restore(3) al comenzar.
  Las provisiones se entregan una sola vez con comprobación de capacidad.
- El audio distingue solicitudes pendientes y voces en reproducción. Respeta
  el retraso intrínseco, evita sintetizar acciones rechazadas y descarta
  sonidos cuyo volumen está silenciado al llegar su inicio.

- Gertrude’s Cat incorpora las etapas originales, leche, sardina preparada,
  búsqueda y recuperación del gatito. La recompensa admite mochila llena y
  utiliza el sistema de mascotas. Las entregas se hacen por diálogo hasta
  disponer de un paquete de objeto sobre NPC.
- Lost City incorpora el viaje a Entrana, restricciones de equipo y familiares,
  el guardián privado, la fabricación del bastón y el acceso a Zanaris.
  Conserva posiciones de acceso y transiciones nativas documentadas.

## Lote de NPC, audio posicional y Priest in Peril

- El catálogo conserva los 8.033 NPC originales y sus cinco campos de animación.
  Las 1.536 ternas activas utilizan 322 efectos distintos. Los eventos de
  ataque, defensa, herida y muerte llegan desde las acciones del servidor.
  Los snapshots y los cambios de HP no generan sonidos inferidos.
- Las secuencias nativas de NPC conservan su encarnación, prioridad y
  cancelación. Una muerte conserva sus fotogramas pendientes durante un
  intervalo finito después de retirar al NPC del mundo.
- El adaptador RT4 traduce los efectos posicionales a los paquetes originales
  26 y 97. El cliente Rust acepta efectos individuales y lotes de zona.
  Las máscaras RT4 de animación de NPC siguen pendientes en #105.
- Priest in Peril incorpora las etapas originales, las llaves, los monumentos,
  el agua bendita, el ataúd y las entregas parciales de 50 esencias. El guardado
  conserva el progreso y evita repetir la recompensa. Las escaleras y algunas
  interacciones utilizan adaptaciones nativas documentadas.
- La revisión independiente de este lote no encontró defectos bloqueantes.
  El recorrido completo a pie con colisiones originales y la escucha mediante
  un dispositivo de audio siguen sin verificarse.

## Verificación del lote de NPC y Priest in Peril

La ejecución del workspace aprobó 269 pruebas unitarias del cliente,
26 pruebas TCP, 168 del protocolo, 31 de base de datos, 14 de configuración
y 7 del launcher. Los objetivos de documentación pasaron. Las omisiones
opcionales se cuentan por separado.

En el servidor pasaron 455 pruebas y falló una prueba antigua de jefes que
comenzaba con el NPC a cero HP. Se corrigieron esa prueba y la de NPC ordinario
para causar una muerte con daño determinista sobre un NPC vivo. Las cuatro
pruebas de contadores de jefes pasaron después del cambio. El primer registro
conserva WORKSPACE_EXIT=101. La repetición completa del servidor aprobó las 456 pruebas, con dos omisiones
opcionales y SERVER_EXIT=0 en npc-priest-server-final.log. Este resultado
corresponde al código publicado en cc75b4d508dea173552e47450810b6d2fa4659d7.

Pasaron las pruebas originales de las secuencias de Bork 8754 y 8756 y la
reproducción de efectos de acciones. El comparador Java contrastó 326 efectos
originales no musicales y 14 casos generados. Coincidieron exactamente las
7.373.180 muestras PCM. Estas comprobaciones no utilizan un dispositivo de audio.
La auditoría completa de NPC y sus tres regresiones, las seis regresiones de
hechizos y las diez del descargador selectivo también pasaron.

Los registros de este lote están bajo ~/.cache/rs2009-validation/,
principalmente npc-priest-workspace.log, npc-boss-fixture-fix.log,
npc-priest-server-final.log y npc-synth-java-parity.log. El registro de las
secuencias originales está en /tmp/npc-original-tests.log.

## Verificación anterior de Gertrude y Lost City

La ejecución completa de este lote aprobó 256 pruebas unitarias del cliente,
26 pruebas TCP, 439 del servidor, 30 de base de datos, 14 de configuración y
7 del launcher. Todos los objetivos de documentación terminaron correctamente.
Las pruebas omitidas se mantienen separadas de estas cantidades.

Esa ejecución detectó seis fallos del protocolo debidos al orden del catálogo
de objetos y a comprobaciones anteriores de Lost City. Se corrigieron el orden
y las comprobaciones de la interacción final, el bastón fabricado y el actor
privado. La repetición completa del protocolo aprobó sus 165 pruebas, con siete
omitidas. El registro general conserva WORKSPACE_EXIT=101 de la primera
pasada. La repetición posterior del protocolo terminó con éxito. No se ha
repetido el workspace completo después de estas correcciones.

Los registros persistentes de esta verificación son
misthalin-positional-workspace.log y protocol-integration-fixes-final.log,
bajo ~/.cache/rs2009-validation/. Una revisión independiente de la integración
no encontró defectos bloqueantes. Se corrigió la ubicación desactualizada del
grove de dramen en la documentación regional.

La auditoría de audio aprobó seis pruebas del extractor y contrastó los
41 pares de lanzamiento e impacto con las clases originales. La auditoría del
catálogo volvió a verificar sus 576 archivos con nombre. Estas comprobaciones
usan metadatos de texto y no leen archivos musicales.

Se repitieron seis pruebas opcionales con recursos originales seleccionados.
Pasaron la reproducción de efectos de acciones, los glifos numéricos, el pie
del chat, el HUD fijo, el papel del chat y los rellenos de los orbes. El menú
y las dos sesiones consecutivas de entrada, movimiento y guardado también
pasaron con los binarios de este checkpoint. Estas comprobaciones no recorren
visualmente el mundo completo.

Después de corregir los dos hallazgos de revisión, pasaron las nueve pruebas
específicas de Death Plateau. Incluyen compra atómica, reconexión y sustitución
de los menús pendientes de lámparas, joyería y fabricación de arcos.

La verificación específica del HUD pasó 26 pruebas con recursos originales.
La suite completa del cliente de ese checkpoint pasó 221 pruebas, con 24
omitidas. El subagente de reproducción de sonidos verificó 37 pruebas de audio
y siete de secuencias antes de la integración. Estas cantidades corresponden
a ejecuciones distintas y no se suman como una única suite.

La auditoría de metadatos verificó los 576 nombres y sus indicaciones de
desbloqueo contra la referencia fijada. El extractor también pasó una
repetición sin red utilizando los sectores de metadatos locales.

## Seguimiento de las incidencias

La última consulta confirmada de GitHub devuelve siete incidencias abiertas.
Las incidencias #62, #64, #83 y #102 están cerradas como completadas. El cierre
de #64 incluye los efectos de acciones, hechizos y NPC, comparación PCM exacta
con Java y verificación de recursos originales seleccionados. La escucha
mediante un dispositivo y la cadencia original de combate siguen sin verificarse. El cierre de
Asgarnia incluye las cinco máquinas de estado y las adaptaciones documentadas
anteriormente, con una repetición independiente de las 59 pruebas de aventuras.

| Incidencias | Trabajo pendiente |
| --- | --- |
| #80 | Verificar los requisitos y recompensas restantes de Kandarin. WGS conserva dependencias ausentes y una fuente original inacabada |
| #81, #86, #87 | Completar etapas, mapas e interacciones originales. Las rutas condensadas siguen siendo parciales |
| #89 | Completar desbloqueos por región y misión. Los enums contienen 576 archivos con nombre |
| #105 | Completar codecs y verificar sesiones jugables con los programas Java originales |
| #71 | Cerrar la matriz global tras completar y verificar las áreas anteriores |

Las pruebas que sitúan un personaje en el último paso validan recompensas y
persistencia. La fidelidad de toda una misión requiere además recorrer sus
etapas originales. El daño de los hechizos nativos ya utiliza impactos
diferidos. La reproducción de sonidos y sus límites se detallan en
`effects-runtime.md`.

Los procedimientos de verificación específicos se conservan en `hud.md`,
`effects.md` y `rt4-compatibility.md`. Las pruebas opcionales que requieren
recursos originales deben distinguirse de las que se ejecutan con fixtures.
