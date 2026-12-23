target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }
%dx.types.fouri32 = type { i32, i32, i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare %dx.types.fouri32 @dx.op.waveMatch.i32(i32, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare float @dx.op.waveMultiPrefixOp.f32(i32, float, i32, i32, i32, i32, i8, i8) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

; Function Attrs: nounwind
declare i32 @dx.op.waveMultiPrefixOp.i32(i32, i32, i32, i32, i32, i32, i8, i8) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #3

; Function Attrs: nounwind
declare %dx.types.fouri32 @dx.op.waveActiveBallot(i32, i1) #2

; Function Attrs: nounwind
declare float @dx.op.waveActiveOp.f32(i32, float, i8, i8) #2

define void @sets() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = alloca [4 x float], align 4
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %6 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %1, i32 %5, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %7 = extractvalue %dx.types.ResRet.i32 %6, 0
  %8 = call %dx.types.fouri32 @dx.op.waveMatch.i32(i32 165, i32 %7)  ; WaveMatch(value)
  %9 = extractvalue %dx.types.fouri32 %8, 0
  %10 = extractvalue %dx.types.fouri32 %8, 1
  %11 = extractvalue %dx.types.fouri32 %8, 2
  %12 = extractvalue %dx.types.fouri32 %8, 3
  %13 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 %5, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %14 = extractvalue %dx.types.ResRet.f32 %13, 0
  %15 = call float @dx.op.waveMultiPrefixOp.f32(i32 166, float %14, i32 %9, i32 %10, i32 %11, i32 %12, i8 0, i8 0)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %16 = call float @dx.op.waveMultiPrefixOp.f32(i32 166, float %14, i32 %9, i32 %10, i32 %11, i32 %12, i8 4, i8 0)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %17 = call float @dx.op.waveMultiPrefixOp.f32(i32 166, float 2.000000e+00, i32 %9, i32 %10, i32 %11, i32 %12, i8 4, i8 0)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %18 = fmul fast float %17, 2.000000e+00
  %19 = fadd fast float %15, %18
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %5, i32 0, float %19, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %20 = call i32 @dx.op.waveMultiPrefixOp.i32(i32 166, i32 %5, i32 %9, i32 %10, i32 %11, i32 %12, i8 1, i8 1)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %21 = call i32 @dx.op.waveMultiPrefixOp.i32(i32 166, i32 %5, i32 %9, i32 %10, i32 %11, i32 %12, i8 2, i8 1)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %22 = or i32 %21, %5
  %23 = add i32 %20, %22
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %3, i32 %5, i32 0, i32 %23, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  call void @dx.op.barrier(i32 80, i32 10)  ; Barrier(barrierMode)
  %24 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %3, i32 %5, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %25 = extractvalue %dx.types.ResRet.i32 %24, 0
  %26 = call %dx.types.fouri32 @dx.op.waveActiveBallot(i32 116, i1 true)  ; WaveActiveBallot(cond)
  %27 = extractvalue %dx.types.fouri32 %26, 0
  %28 = extractvalue %dx.types.fouri32 %26, 1
  %29 = extractvalue %dx.types.fouri32 %26, 2
  %30 = extractvalue %dx.types.fouri32 %26, 3
  %31 = call i32 @dx.op.waveMultiPrefixOp.i32(i32 166, i32 %5, i32 %27, i32 %28, i32 %29, i32 %30, i8 3, i8 1)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %32 = call %dx.types.fouri32 @dx.op.waveActiveBallot(i32 116, i1 true)  ; WaveActiveBallot(cond)
  %33 = extractvalue %dx.types.fouri32 %32, 0
  %34 = call i32 @dx.op.waveMultiPrefixOp.i32(i32 166, i32 %5, i32 %33, i32 0, i32 0, i32 0, i8 0, i8 1)  ; WaveMultiPrefixOp(value,mask0,mask1,mask2,mask3,op,sop)
  %35 = add i32 %31, %34
  %36 = add i32 %25, %35
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %3, i32 %5, i32 0, i32 %36, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  call void @dx.op.barrier(i32 80, i32 8)  ; Barrier(barrierMode)
  %37 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 %5, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %38 = extractvalue %dx.types.ResRet.f32 %37, 0
  br label %39

; <label>:39                                      ; preds = %46, %0
  %40 = phi i32 [ 0, %0 ], [ %53, %46 ]
  %41 = icmp slt i32 %40, 2
  br i1 %41, label %46, label %42

; <label>:42                                      ; preds = %39
  %43 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 2
  %44 = load float, float* %43, align 4
  %45 = fadd fast float %38, %44
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %5, i32 0, float %45, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void

; <label>:46                                      ; preds = %39
  %47 = call float @dx.op.waveActiveOp.f32(i32 119, float %14, i8 0, i8 0)  ; WaveActiveOp(value,op,sop)
  %48 = call float @dx.op.waveActiveOp.f32(i32 119, float %14, i8 0, i8 0)  ; WaveActiveOp(value,op,sop)
  %49 = mul i32 %40, 2
  %50 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 %49
  store float %47, float* %50, align 4
  %51 = add i32 %49, 1
  %52 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 %51
  store float %48, float* %52, align 4
  %53 = add i32 %40, 1
  br label %39
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }
attributes #3 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 5}
!4 = !{null, !5, null, null}
!5 = !{!6, !8, !9}
!6 = !{i32 0, %"class.RWStructuredBuffer<unsigned int>"* undef, !"keys", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{i32 1, %"class.RWStructuredBuffer<float>"* undef, !"sums", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!9 = !{i32 2, %"class.RWStructuredBuffer<unsigned int>"* undef, !"bits", i32 0, i32 2, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!10 = !{void ()* @sets, !"sets", null, !4, !11}
!11 = !{i32 0, i64 524304, i32 4, !12}
!12 = !{i32 64, i32 1, i32 1}
