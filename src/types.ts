export type GameState = 'idle' | 'waiting' | 'ready' | 'result' | 'early';

export type InputMode = 'mouse' | 'Space' | 'Any';

export interface HistoryEntry {
    id: string;
    timeMs: number;
    date: number;
}
