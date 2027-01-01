/** Ways to pick records out of the lab's log. */

export const getRecordsOfKind = (records, kind) => records.filter((record) => record.kind === kind);

/** The events of one kind, as crossterm or the reader gave them. */
export const listEvents = (records, kind) => getRecordsOfKind(records, 'event')
  .map((record) => record.event).filter((event) => event.kind === kind);

/** Everything one of the lab's writers wrote, or all of them. */
export const joinOutput = (records, writer) => getRecordsOfKind(records, 'output')
  .filter((record) => writer === undefined || record.writer === writer).map((record) => record.text).join('');
