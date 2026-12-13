import { Candle, DepthLevel, SettlementJob, Trade } from "../types";

const decimal = 1000000;

export const transformer = {
  bids: (bids: DepthLevel[]) => {
    return bids.map((item) => ({
      ...item,
      price: item.price / decimal
    }))
  },
  asks: (asks: DepthLevel[]) => {
    return asks.map((item) => ({
      ...item,
      price: item.price / decimal
    }))
  },
  trades: (tr: Trade[]) => {
    return tr.map(item => ({
      ...item,
      price: item.price / decimal
    }))
  },
  settlements: (st: SettlementJob[]) => {
    return st.map(item => ({
      ...item,
      trade: {
        ...item.trade,
        price: item.trade.price / decimal
      }
    }))
  },
  candles: (candles: Candle[]) => (candles.map(({ time, open, close, high, low, volume }) => ({
    time,
    open: open / decimal,
    close: close / decimal,
    high: high / decimal,
    low: low / decimal,
    volume
  })))

}
