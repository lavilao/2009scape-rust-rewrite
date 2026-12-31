# Estado de la reescritura al 31 de diciembre de 2026

La integración continúa en `main`. Esta actualización sustituye las cantidades
de incidencias pendientes del informe del día anterior. El objetivo completo
sigue pendiente.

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
  El audio específico de los hechizos elementales usa identificadores
  explícitos y retrasos separados de lanzamiento e impacto.

## Verificación de esta integración

La ejecución completa del workspace terminó con 781 pruebas aprobadas,
ninguna fallida y 35 omitidas. Incluye 204 pruebas unitarias del cliente,
26 pruebas de integración TCP, 151 del protocolo y 356 del servidor.
Las omisiones conservan sus dependencias o requisitos específicos.

Además se ejecutaron con la caché parcial original ocho pruebas del HUD,
cuatro de fuentes bitmap y una de efectos de sonido. Las cuatro pruebas
del descargador selectivo también pasaron. `cargo fmt --all` y
`git diff --check` terminaron sin errores.

## Seguimiento de las incidencias

La consulta de GitHub de esta fecha devuelve once incidencias abiertas.

| Incidencias | Trabajo pendiente |
| --- | --- |
| #62 | Estados originales de los controles del chat y paridad visual completa de la interfaz fija |
| #64 | Audio del resto de hechizos, reproducción posicional remota y verificación de prioridades y cancelaciones durante la reproducción |
| #80, #81, #83, #86, #87 | Etapas, mapas e interacciones originales de las misiones. Las rutas condensadas actuales siguen siendo parciales |
| #89 | Catálogo completo de 668 pistas, nombres y condiciones de desbloqueo |
| #102 | Ampliar pistas y eventos hasta cubrir el contenido y condiciones originales |
| #105 | Completar codecs y verificar sesiones jugables con los programas Java originales |
| #71 | Cerrar la matriz global tras completar y verificar las áreas anteriores |

Las pruebas que sitúan un personaje en el último paso validan recompensas y
persistencia. La fidelidad de toda una misión requiere además recorrer sus
etapas originales. El daño de los hechizos nativos sigue resolviéndose
inmediatamente, aunque los efectos de audio tengan retrasos separados.

Los procedimientos de verificación específicos se conservan en `hud.md`,
`effects.md` y `rt4-compatibility.md`. Las pruebas opcionales que requieren
recursos originales deben distinguirse de las que se ejecutan con fixtures.
