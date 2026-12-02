// 2026-11-30：保留原型像素绘制数据与所有状态，补充 TypeScript 类型。
    export function getLambySVG(state: string = 'idle', size: number = 48) {
      const O = '#5A3E2B';
      const W = '#FAF6E6';
      const S = '#E5DEC0';
      const F = '#FFE7D1';
      const E = '#2C353D';
      const B = '#F59E9B';
      const H = '#E5B25D';
      const G = '#6F8F76';
      const G2 = '#9DC0A4';

      const px = (x: number, y: number, w: number, h: number, fill: string) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}"/>`;

      if (state === 'lying') {
        const lyingPixels = [

          px(5, 8, 2, 1, O), px(15, 8, 2, 1, O),
          px(4, 9, 1, 2, O), px(5, 9, 2, 2, H), px(7, 9, 1, 1, O),
          px(14, 9, 1, 1, O), px(15, 9, 2, 2, H), px(17, 9, 1, 2, O),

          px(6, 10, 10, 1, O),
          px(4, 11, 2, 1, O), px(6, 11, 10, 1, W), px(16, 11, 2, 1, O),

          px(1, 14, 2, 2, S), px(0, 14, 1, 2, O), px(1, 13, 2, 1, O), px(1, 16, 2, 1, O),

          px(3, 12, 1, 6, O), px(4, 12, 2, 6, W), px(16, 12, 2, 6, W), px(18, 12, 1, 6, O),
          px(6, 12, 10, 1, O), px(5, 13, 1, 5, O), px(16, 13, 1, 5, O),
          px(6, 13, 10, 5, F),

          px(7, 15, 2, 1, E), px(13, 15, 2, 1, E),
          px(6, 16, 2, 1, B), px(14, 16, 2, 1, B),

          px(4, 18, 18, 1, O),
          px(4, 19, 1, 2, O), px(5, 19, 16, 2, W), px(21, 19, 1, 2, O),
          px(5, 20, 16, 1, S),
          px(5, 21, 16, 1, O),

          px(1, 19, 4, 3, G), px(2, 20, 2, 1, G2)
        ];
        return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" shape-rendering="crispEdges" style="image-rendering:pixelated;display:block;" xmlns="http://www.w3.org/2000/svg">${lyingPixels.join('')}</svg>`;
      }

      const pixels = [

        px(6, 2, 2, 1, O), px(16, 2, 2, 1, O),
        px(5, 3, 1, 2, O), px(6, 3, 2, 2, H), px(8, 3, 1, 1, O),
        px(15, 3, 1, 1, O), px(16, 3, 2, 2, H), px(18, 3, 1, 2, O),

        px(7, 4, 10, 1, O),
        px(5, 5, 2, 1, O), px(7, 5, 10, 1, W), px(17, 5, 2, 1, O),
        px(4, 6, 1, 1, O), px(5, 6, 14, 1, W), px(19, 6, 1, 1, O),

        px(2, 8, 2, 1, O), px(20, 8, 2, 1, O),
        px(1, 9, 1, 3, O), px(2, 9, 2, 3, S), px(20, 9, 2, 3, S), px(22, 9, 1, 3, O),
        px(2, 12, 2, 1, O), px(20, 12, 2, 1, O),

        px(4, 7, 1, 7, O), px(5, 7, 2, 7, W), px(17, 7, 2, 7, W), px(19, 7, 1, 7, O),
        px(7, 6, 10, 1, O),
        px(6, 7, 1, 6, O), px(17, 7, 1, 6, O),
        px(7, 7, 10, 6, F),

        px(7, 13, 10, 1, O),
        px(5, 14, 1, 1, O), px(6, 14, 12, 1, S), px(18, 14, 1, 1, O),
        px(6, 15, 12, 1, O),

        px(7, 11, 2, 1, B), px(15, 11, 2, 1, B),
      ];

      if (state === 'hop') {
        pixels.push(
          px(8, 10, 1, 1, E), px(9, 9, 1, 1, E), px(10, 10, 1, 1, E),
          px(13, 10, 1, 1, E), px(14, 9, 1, 1, E), px(15, 10, 1, 1, E)
        );
      } else if (state === 'stretch') {
        pixels.push(px(8, 10, 2, 1, E), px(14, 10, 2, 1, E));
      } else {
        pixels.push(`<g class="lamby-eye">${px(8, 9, 2, 2, E)}${px(14, 9, 2, 2, E)}</g>`);
      }

      pixels.push(
        px(7, 16, 1, 5, O), px(8, 16, 8, 5, W), px(16, 16, 1, 5, O),
        px(8, 20, 8, 1, S),
        px(7, 21, 4, 1, O), px(13, 21, 4, 1, O),
        px(8, 21, 2, 1, S), px(14, 21, 2, 1, S),
        px(8, 22, 2, 1, O), px(14, 22, 2, 1, O)
      );

      if (state === 'hop' || state === 'stretch') {
        pixels.push(
          px(4, 14, 2, 1, O), px(4, 15, 1, 2, O), px(5, 15, 2, 2, W), px(6, 17, 1, 1, O),
          px(18, 14, 2, 1, O), px(19, 15, 1, 2, O), px(17, 15, 2, 2, W), px(17, 17, 1, 1, O),
          px(11, 17, 2, 2, G)
        );
      } else if (state === 'cup') {

        pixels.push(
          px(4, 14, 2, 2, W), px(3, 14, 1, 2, O), px(6, 14, 1, 2, O),
          px(18, 14, 2, 2, W), px(20, 14, 1, 2, O), px(17, 14, 1, 2, O),
          px(9, 13, 6, 4, G2), px(9, 13, 6, 1, O), px(9, 17, 6, 1, O), px(8, 14, 1, 3, O), px(15, 14, 1, 3, O)
        );
      } else {
        pixels.push(
          px(5, 16, 2, 3, W), px(4, 16, 1, 3, O), px(5, 19, 2, 1, O),
          px(17, 16, 2, 3, W), px(19, 16, 1, 3, O), px(17, 19, 2, 1, O),
          px(11, 17, 2, 2, G), px(11, 16, 1, 1, G2)
        );
      }

      const cls = state === 'hop' ? 'lamby-hop' : '';
      return `<svg class="${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" shape-rendering="crispEdges" style="image-rendering:pixelated;display:block;" xmlns="http://www.w3.org/2000/svg">${pixels.join('')}</svg>`;
    }

