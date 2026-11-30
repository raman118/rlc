# Generated media

The demux integration test generates a one-second 64x48 MPEG-4/PCM Matroska
sample using ffmpeg lavfi into target/test-media/. No third-party media is stored.
Run cargo test; ffmpeg must be on PATH. The test checks container/streams,
duration, packet ownership/timestamps, EOF, seek generations and input errors.
