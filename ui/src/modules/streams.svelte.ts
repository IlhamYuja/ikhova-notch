import { invoke } from '@tauri-apps/api/core';
import { load, save } from './store';
import { player, type Track } from './player.svelte';

/** Sama dengan struct di src-tauri/src/modules/radio.rs. */
export interface Station {
  id: string;
  name: string;
  url: string;
  favicon: string;
  tags: string;
  country: string;
}

export interface Podcast {
  id: string;
  name: string;
  author: string;
  feed: string;
  artwork: string;
}

export interface Episode {
  title: string;
  url: string;
  published: string;
  durationMs: number;
  image: string;
}

export const searchRadio = (query: string) => invoke<Station[]>('radio_search', { query });
export const searchPodcasts = (query: string) => invoke<Podcast[]>('podcast_search', { query });
export const podcastEpisodes = (feed: string) => invoke<Episode[]>('podcast_episodes', { feed });

export function stationTrack(s: Station): Track {
  return { path: s.id, url: s.url, title: s.name, artist: s.tags || s.country || 'Radio', album: '', durationMs: 0, folder: '', cover: s.favicon || undefined, live: true };
}

export function episodeTrack(e: Episode, p: Podcast): Track {
  return { path: e.url, url: e.url, title: e.title, artist: p.name, album: p.name, durationMs: e.durationMs, folder: '', cover: e.image || p.artwork || undefined };
}

class StreamsStore {
  stations = $state<Station[]>([]);
  podcasts = $state<Podcast[]>([]);
  private started = false;

  async init() {
    if (this.started) return;
    this.started = true;
    this.stations = await load<Station[]>('radio-favorites', []);
    this.podcasts = await load<Podcast[]>('podcast-subscriptions', []);
  }

  isStation(id: string) {
    return this.stations.some((s) => s.id === id);
  }

  toggleStation(s: Station) {
    this.stations = this.isStation(s.id) ? this.stations.filter((x) => x.id !== s.id) : [s, ...this.stations];
    save('radio-favorites', JSON.parse(JSON.stringify(this.stations)));
  }

  isPodcast(id: string) {
    return this.podcasts.some((p) => p.id === id);
  }

  togglePodcast(p: Podcast) {
    this.podcasts = this.isPodcast(p.id) ? this.podcasts.filter((x) => x.id !== p.id) : [p, ...this.podcasts];
    save('podcast-subscriptions', JSON.parse(JSON.stringify(this.podcasts)));
  }

  playStation(s: Station) {
    player.playList([stationTrack(s)], 0);
  }
}

export const streams = new StreamsStore();
