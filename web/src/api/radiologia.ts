/** Radiología: cuadro mensual subido y análisis de una semana (an/web/rutas_radiologia.py). */
import { ErrorApi } from "./cliente";

export interface Archivo { id: number; nombre: string; tamano: number; subido: string; subido_por: string | null }
export interface Semanas { hoja: string; semanas: { lunes: string; etiqueta: string }[]; defecto: string }
export interface Tarjeta { titulo: string; valor: number | string; nivel: "ok" | "warn" | "error" | "info"; detalle: string }
export interface Cobertura { servicio: string; dias: { n: number; faltan: string[] }[] }
export interface Resumen { semana: string; tarjetas: Tarjeta[]; cobertura: Cobertura[]; dias: string[]; aviso: string; festivos: string[] }
export interface Alertas {
  revision: { fecha: string | null; corta: string; medico: string; problema: string }[];
  descanso: { fecha: string; corta: string; medico: string; regla: string }[];
  pendientes: { fecha: string; corta: string; servicio: string; franja: string; que: string }[];
}
export interface Equidad {
  medico: string; semana: number; jornada: number | null; mes: number | null; meta: number | null; pendiente: number | null;
  noches: number | null; domingos: number | null; festivos: number | null; findes_libres: number | null; disponibilidades: number;
  pte_ant: number | null; de_horas: number | null; dic: number | null; final: number | null;
  z: number | null; m: number | null; t: number | null; urg: number | null;
}
export interface Control {
  catalogo: { codigo: string; tipo: string; mensaje: string }[];
  totales: { medico: string; campo: string; libro: number | null; calculado: number | null; sin_valor?: boolean; mensaje?: string }[];
  reglas_libro: Record<"turg" | "nurg" | "ccc", { fecha: string; medico: string }[]>;
  discrepancias_reglas: { fecha: string; medico: string; regla: string; libro: string; calculado: string }[];
  chequeo: { filas: { codigo: string; marcas: { fecha: string; marca: string }[] }[] } | null;
  chequeo_cobertura: { fila: number; etiqueta: string; valores: (number | null)[] }[];
}
export interface Semana { resumen: Resumen; alertas: Alertas; equidad: Equidad[]; agendas: Record<string, string>; cambios: { version_anterior: string | null; lista: string[] }; control: Control }
export interface CeldaHoja { texto: string; fondo: string | null; negrita: boolean; color: string | null }
export interface Hoja { hoja: string; titulo: string; filas: CeldaHoja[][]; fusiones: [number, number, number, number][] }
export interface EquidadMeses {
  meses: string[]; fallidos: string[];
  filas: {
    medico: string; meses: string[]; mes: number | null; meta: number | null; pendiente: number | null; noches: number | null;
    domingos: number | null; festivos: number | null; findes_libres: number | null; disponibilidades: number | null;
    pte_ant: number | null; de_horas: number | null; dic: number | null; final: number | null;
    z: number | null; m: number | null; t: number | null; urg: number | null;
  }[];
}

export const base = (area: number) => `/api/areas/${area}`;
export const rutaSemana = (area: number, archivo: number, lunes: string) => `${base(area)}/archivos/${archivo}/semanas/${lunes}`;

/** El cuerpo va crudo (sin multipart): el nombre viaja en una cabecera (no en la URL, que queda en los registros). Los errores traen el mensaje en español de la API. */
export async function subirCuadro(area: number, archivo: File): Promise<Archivo> {
  let r: Response;
  try {
    r = await fetch(`${base(area)}/archivos`, {
      method: "POST", headers: { "Content-Type": "application/octet-stream", "X-Nombre-Archivo": encodeURIComponent(archivo.name) }, body: archivo,
    });
  } catch {
    throw new ErrorApi(0, "No hay conexión con el servidor. Revisa la red e inténtalo de nuevo.");
  }
  const datos = await r.json().catch(() => null);
  if (!r.ok) throw new ErrorApi(r.status, typeof datos?.detalle === "string" ? datos.detalle : "No se pudo subir el archivo");
  return datos as Archivo;
}

export interface Exporte { id: number; periodo_id: number; numero: number; nombre_archivo: string; bytes: number; creado: string; creado_por: string | null; cambios: number }
export const rutaDescarga = (area: number, e: Pick<Exporte, "id" | "periodo_id">) => `${base(area)}/periodos/${e.periodo_id}/exportes/${e.id}/descargar`;
