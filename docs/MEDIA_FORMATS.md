# Media formats

RLC opens readable, self-contained local files. The file’s container and the
codecs of its audio and video streams determine whether playback works.

| Type | Examples |
| --- | --- |
| Video containers | MP4/MOV, Matroska (MKV), WebM, AVI, ASF, MPEG program and transport streams |
| Audio containers and elementary streams | WAV, FLAC, MP3, AAC, Ogg, AIFF, APE, AU, AC-3, E-AC-3 |
| Raw video streams | H.264 and HEVC |
| Text subtitles | External UTF-8 SRT and ASS/SSA, and embedded text subtitle tracks such as SRT and ASS in Matroska |
| Local playlists | UTF-8 M3U and M3U8 with local paths |

The table describes containers the player accepts for probing. Playback also
requires a decoder in the artifact’s FFmpeg build. Linux execution evidence
includes H.264/AAC MP4 and MPEG-4 Part 2/PCM Matroska. Other codec and container
combinations may work without having a dedicated playback check. See the
[verification record](../.engineering/VERIFICATION.md) for the tested files
and conditions.

Network streams, adaptive streaming manifests, discs, bitmap subtitles and
HDR tone mapping are outside the initial release scope. For subtitle setup,
see the [user guide](USER_GUIDE.md#subtitles-and-tracks).
