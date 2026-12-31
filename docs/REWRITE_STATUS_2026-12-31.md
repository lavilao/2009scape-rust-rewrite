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
- El chat fijo utiliza las imágenes y estados originales de sus controles.
  La incidencia #62 se cerró después de verificar sus criterios publicados.
- Los impactos mágicos conservan el objetivo elegido al lanzar el hechizo y
  aplican el daño después del retraso correspondiente. La muerte, retirada o
  reaparición del objetivo invalida impactos pendientes de su vida anterior.
- Las pistas usan identificadores y destinos originales dentro de una ruta
  seleccionada por nivel. La migración conserva inventario, banco y carga
  de familiares. Los mapas y puzles tienen una presentación nativa propia.
- El catálogo incorpora 576 archivos con nombre verificados contra el volcado
  de texto y los enums originales. La auditoría solicita exclusivamente
  metadatos y no descarga archivos musicales.
- Kandarin corrige recompensas de Waterfall, Tree Gnome Village, Observatory
  y Sea Slug. WGS comprueba cinco requisitos disponibles y conserva el mínimo
  de 270 QP. Sus dependencias ausentes siguen pendientes.

## Verificación de esta integración

La última ejecución completa terminó con 816 pruebas aprobadas, una fallida
y 36 omitidas. El único fallo fue la prueba TCP de pistas, que aún esperaba
el recorrido anterior. Pasaron 221 pruebas unitarias del cliente, 25 pruebas
TCP, 158 del protocolo y 367 del servidor, además de configuración y base de
datos. La prueba TCP actualizada pasó después en una ejecución específica
de 35,86 segundos. La nueva integración completa sigue en validación.

La verificación específica del HUD pasó 26 pruebas con recursos originales.
La suite completa del cliente de ese checkpoint pasó 221 pruebas, con 24
omitidas. El subagente de reproducción de sonidos verificó 37 pruebas de audio
y siete de secuencias antes de la integración. Estas cantidades corresponden
a ejecuciones distintas y no se suman como una única suite.

La auditoría de metadatos verificó los 576 nombres y sus indicaciones de
desbloqueo contra la referencia fijada. El extractor también pasó una
repetición sin red utilizando los sectores de metadatos locales.

## Seguimiento de las incidencias

La última consulta confirmada de GitHub devuelve diez incidencias abiertas.
La incidencia #62 está cerrada como completada.

| Incidencias | Trabajo pendiente |
| --- | --- |
| #64 | Verificar la integración de reproducción, prioridades y cancelaciones. Completar sonidos e información remota aún ausentes |
| #80 | Verificar los requisitos y recompensas restantes de Kandarin. WGS conserva dependencias ausentes y una fuente original inacabada |
| #81, #83, #86, #87 | Completar etapas, mapas e interacciones originales. Las rutas condensadas siguen siendo parciales |
| #89 | Completar desbloqueos por región y misión. Los enums contienen 576 archivos con nombre |
| #102 | Terminar la validación TCP del recorrido actualizado y publicar la implementación verificada |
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
