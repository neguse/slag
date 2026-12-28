target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWTexture2D<unsigned long long>" = type { i64 }
%"class.RWTexture2DArray<unsigned long long>" = type { i64 }
%"class.RWStructuredBuffer<vector<unsigned int, 2> >" = type { <2 x i32> }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare i64 @dx.op.atomicBinOp.i64(i32, %dx.types.Handle, i32, i32, i32, i32, i64) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.textureStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32, i8) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #1

define void @draw() {
  %1 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %1, %dx.types.ResourceProperties { i32 4098, i32 263 })  ; AnnotateHandle(res,props)
  %3 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 1, i32 1, i32 0, i8 1 }, i32 1, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 4103, i32 263 })  ; AnnotateHandle(res,props)
  %5 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 2, i32 2, i32 0, i8 1 }, i32 2, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %5, %dx.types.ResourceProperties { i32 4098, i32 263 })  ; AnnotateHandle(res,props)
  %7 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 3, i32 3, i32 0, i8 1 }, i32 3, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %8 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %7, %dx.types.ResourceProperties { i32 4098, i32 263 })  ; AnnotateHandle(res,props)
  %9 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 4, i32 4, i32 0, i8 1 }, i32 4, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %10 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %9, %dx.types.ResourceProperties { i32 4620, i32 8 })  ; AnnotateHandle(res,props)
  %11 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %12 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %13 = call i32 @dx.op.threadId.i32(i32 93, i32 2)  ; ThreadId(component)
  %14 = zext i32 %13 to i64
  %15 = shl i64 %14, 32
  %16 = zext i32 %11 to i64
  %17 = or i64 %15, %16
  %18 = call i64 @dx.op.atomicBinOp.i64(i32 78, %dx.types.Handle %2, i32 7, i32 %11, i32 %12, i32 undef, i64 %17)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %19 = call i64 @dx.op.atomicBinOp.i64(i32 78, %dx.types.Handle %4, i32 6, i32 %11, i32 %12, i32 %13, i64 %17)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %20 = call %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32 66, %dx.types.Handle %6, i32 undef, i32 %11, i32 %12, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %21 = extractvalue %dx.types.ResRet.i32 %20, 0
  %22 = extractvalue %dx.types.ResRet.i32 %20, 1
  %23 = zext i32 %21 to i64
  %24 = zext i32 %22 to i64
  %25 = shl i64 %24, 32
  %26 = or i64 %23, %25
  %27 = icmp ugt i64 %26, %17
  br i1 %27, label %28, label %32

; <label>:28                                      ; preds = %0
  %29 = lshr i64 %26, 32
  %30 = trunc i64 %26 to i32
  %31 = trunc i64 %29 to i32
  call void @dx.op.textureStore.i32(i32 67, %dx.types.Handle %8, i32 %12, i32 %11, i32 undef, i32 %30, i32 %31, i32 %30, i32 %30, i8 15)  ; TextureStore(srv,coord0,coord1,coord2,value0,value1,value2,value3,mask)
  br label %32

; <label>:32                                      ; preds = %28, %0
  %33 = trunc i64 %26 to i32
  %34 = call %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32 66, %dx.types.Handle %8, i32 undef, i32 %11, i32 %12, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %35 = extractvalue %dx.types.ResRet.i32 %34, 0
  %36 = extractvalue %dx.types.ResRet.i32 %34, 1
  %37 = zext i32 %35 to i64
  %38 = zext i32 %36 to i64
  %39 = shl i64 %38, 32
  %40 = or i64 %37, %39
  %41 = lshr i64 %40, 32
  %42 = trunc i64 %41 to i32
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %10, i32 %11, i32 0, i32 %33, i32 %42, i32 undef, i32 undef, i8 3, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!13}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 6}
!4 = !{null, !5, null, null}
!5 = !{!6, !8, !9, !11, !12}
!6 = !{i32 0, %"class.RWTexture2D<unsigned long long>"* undef, !"nearest", i32 0, i32 0, i32 1, i32 2, i1 false, i1 false, i1 false, !7}
!7 = !{i32 0, i32 7, i32 3, i1 true}
!8 = !{i32 1, %"class.RWTexture2DArray<unsigned long long>"* undef, !"farthest", i32 0, i32 1, i32 1, i32 7, i1 false, i1 false, i1 false, !7}
!9 = !{i32 2, %"class.RWTexture2D<unsigned long long>"* undef, !"before", i32 0, i32 2, i32 1, i32 2, i1 false, i1 false, i1 false, !10}
!10 = !{i32 0, i32 7}
!11 = !{i32 3, %"class.RWTexture2D<unsigned long long>"* undef, !"after", i32 0, i32 3, i32 1, i32 2, i1 false, i1 false, i1 false, !10}
!12 = !{i32 4, %"class.RWStructuredBuffer<vector<unsigned int, 2> >"* undef, !"result", i32 0, i32 4, i32 1, i32 12, i1 false, i1 false, i1 false, !2}
!13 = !{void ()* @draw, !"draw", null, !4, !14}
!14 = !{i32 0, i64 135266320, i32 4, !15}
!15 = !{i32 1, i32 1, i32 1}
